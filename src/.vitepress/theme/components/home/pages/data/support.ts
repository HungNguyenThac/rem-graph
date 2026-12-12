import type { LocalizedProductPage } from "../product-types";

const REPO_URL = "https://github.com/HungNguyenThac/rem-graph";

const SUPPORT_DIAG_CLI = `# 1. Check installed version, index/WAL state & running MCP servers
rem-graph --version
rem-graph status .
rem-graph mcp list

# 2. Inspect Layer-Lens worktree hierarchy & sync with debug trace
rem-graph layers .
rem-graph sync . --debug

# 3. Capture structured JSONL diagnostics for a GitHub issue
rem-graph index . --debug-log /tmp/rem-graph-index.jsonl`;

export const SUPPORT_DATA: LocalizedProductPage = {
  en: {
    slug: "support",
    hero: {
      eyebrow: "REMGRAPH SUPPORT · ENGINEERS, NOT TICKETS",
      title: "Direct engineering support, local diagnostics, and open issue tracking.",
      subtitle:
        "RemGraph runs 100% locally under the MIT license. Troubleshoot indexing, MCP stdio/HTTP setup, or Layer-Lens worktrees with built-in debug logs, reproducible docs, and direct maintainer channels on GitHub.",
      primaryCta: { label: "Open GitHub Issues", href: `${REPO_URL}/issues`, external: true },
      secondaryCta: {
        label: "Read Troubleshooting Guide",
        href: "/docs/reference/troubleshooting",
      },
      theme: "dark",
      visual: {
        kind: "code",
        blocks: [
          {
            id: "sup-diag",
            title: "Built-in local diagnostics & JSONL trace",
            code: SUPPORT_DIAG_CLI,
          },
        ],
        note: "All diagnostics run locally and write to local disk — share only the redacted snippet you choose to attach to an issue.",
      },
    },
    stats: [
      { value: "MIT OSS", label: "Transparent source & public issue tracker" },
      { value: "1:1 CLI/MCP", label: "Reproduce any agent query in your terminal" },
      { value: "--debug-log", label: "Structured JSONL indexing diagnostics" },
      { value: "0 telemetry", label: "No background crash uploads or hidden beacons" },
    ],
    splits: [
      {
        eyebrow: "SELF-SERVICE DIAGNOSTICS",
        title: "Pinpoint parser, daemon, or MCP issues in minutes",
        description:
          "Because CLI and MCP share the exact same deterministic SQLite/FTS5 query engine, every agent issue can be reproduced directly in your shell without waiting on a hosted SaaS support queue.",
        bullets: [
          "Run rem-graph sync . --debug or rem-graph index . --debug-log /tmp/rem-graph-index.jsonl to capture structured parser timings and skipped files.",
          "Inspect index/WAL health with rem-graph status . and active MCP servers with rem-graph mcp list (or rem-graph http status).",
          "Verify Layer-Lens parent/child branch mappings with rem-graph layers <project>.",
          "Check MCP configuration paths for Claude Code, Cursor, Codex, and OpenCode in the Agents Guide.",
        ],
        cta: { label: "Open Troubleshooting Docs →", href: "/docs/reference/troubleshooting" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Symptom", "First Local Check", "Reference Doc"],
          rows: [
            [
              { text: "Agent cannot see MCP tools", strong: true },
              { code: "rem-graph install" },
              { text: "Agents Guide" },
            ],
            [
              { text: "Missing symbols or parser edge case", strong: true },
              { code: "rem-graph index . --debug" },
              { text: "Troubleshooting" },
            ],
            [
              { text: "Child worktree out of sync", strong: true },
              { code: "rem-graph layers ." },
              { text: "Layer-Lens" },
            ],
            [
              { text: "Stale flows in pull request", strong: true },
              { code: "rem-graph flows check" },
              { text: "CLI Reference" },
            ],
          ],
          note: "Every diagnostic command runs offline with zero external network access.",
        },
      },
      {
        eyebrow: "SUPPORT CHANNELS",
        title: "Pick the right path for bugs, rollouts, or security disclosures",
        description:
          "Whether you are filing a tree-sitter grammar edge case, rolling out Layer-Lens across a large monorepo, or reporting a security issue, each channel routes directly to maintainers.",
        bullets: [
          "Public bugs & language extractor requests go to GitHub Issues with your rem-graph --version output.",
          "Monorepo rollout & team workflow inquiries can use the Contact Maintainers form.",
          "Security reports follow our documented responsible disclosure process in SECURITY.md.",
          "Architecture & data-model internals are documented openly so teams can audit or patch locally.",
        ],
        cta: { label: "Contact Maintainers →", href: "/contact-us" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "agentic-mcp-worktrees",
          alt: "RemGraph deterministic CLI and MCP architecture allowing engineers to reproduce agent queries locally",
          caption:
            "Reproduce any coding-agent query deterministically via CLI before filing an issue.",
        },
      },
    ],
    cards: {
      eyebrow: "SUPPORT PATHS",
      title: "Three open channels — zero paywalled docs",
      description:
        "Every guide, benchmark script, and troubleshooting playbook is publicly accessible.",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "SELF-SERVICE",
          title: "Docs, FAQ & Troubleshooting",
          desc: "Step-by-step setup for 15+ agents, CLI/MCP references, and JSONL debug flag playbooks.",
        },
        {
          tag: "COMMUNITY OSS",
          title: "GitHub Issues & Releases",
          desc: "Track parser fixes, language requests, SHA-256 release notes, and reproducible bug reports.",
        },
        {
          tag: "TEAMS & SECURITY",
          title: "Maintainer & Security Channels",
          desc: "Reach maintainers via /contact-us for monorepo rollouts or SECURITY.md for private disclosures.",
        },
      ],
    },
    faq: {
      eyebrow: "FAQ",
      title: "Support & troubleshooting questions",
      items: [
        {
          question: "What information helps maintainers resolve a bug report fastest?",
          answer:
            "Include rem-graph --version, your OS/architecture, the exact CLI or MCP command, and a minimal reproduction snippet (or redacted --debug-log excerpt).",
        },
        {
          question: "Does RemGraph collect telemetry or crash dumps automatically?",
          answer:
            "Never. RemGraph has zero telemetry and zero automatic crash reporting. Diagnostic logs are created only when you pass --debug or --debug-log.",
        },
        {
          question: "How do I request support for a new programming language or framework?",
          answer:
            "Open a GitHub Issue or use the Contact page with sample source files and the symbol/call-edge patterns you need extracted.",
        },
      ],
    },
    cta: {
      eyebrow: "NEED HELP?",
      title: "Talk directly with the people building RemGraph",
      subtitle:
        "Open a GitHub issue for reproducible bugs or reach out via our contact form for team deployments.",
      primaryCta: { label: "Contact Maintainers", href: "/contact-us" },
      secondaryCta: { label: "Read FAQ", href: "/docs/reference/faq" },
    },
  },

  zh: {
    slug: "support",
    hero: {
      eyebrow: "REMGRAPH 技术支持 · 工程师直接响应",
      title: "透明的开源技术支持、本机诊断工具与公开问题追踪。",
      subtitle:
        "RemGraph 基于 MIT 协议 100% 本机运行。通过内置调试日志、可复现排障文档与 GitHub 维护者渠道，快速解决索引、MCP stdio/HTTP 配置与 Layer-Lens 多工作树问题。",
      primaryCta: { label: "打开 GitHub Issues", href: `${REPO_URL}/issues`, external: true },
      secondaryCta: { label: "阅读故障排查指南", href: "/docs/reference/troubleshooting" },
      theme: "dark",
      visual: {
        kind: "code",
        blocks: [{ id: "sup-diag", title: "内置本机诊断与 JSONL 日志", code: SUPPORT_DIAG_CLI }],
        note: "所有诊断命令均在本机离线执行并写入本地磁盘，仅由你自行决定附带哪些脱敏日志。",
      },
    },
    stats: [
      { value: "MIT 开源", label: "源码透明且问题追踪全程公开" },
      { value: "1:1 CLI/MCP", label: "在终端直接复现任意 Agent 查询" },
      { value: "--debug-log", label: "结构化 JSONL 索引诊断追踪" },
      { value: "零遥测", label: "无后台崩溃上报或隐藏埋点" },
    ],
    splits: [
      {
        eyebrow: "本机自助诊断",
        title: "几分钟内定位解析器、守护进程或 MCP 问题",
        description:
          "由于 CLI 与 MCP 共用同一套确定性 SQLite/FTS5 查询引擎，任何编码助手遇到的问题都可以在终端直接复现，无需等待云端工单排队。",
        bullets: [
          "运行 rem-graph sync . --debug 或 rem-graph index . --debug-log /tmp/rem-graph-index.jsonl 记录解析耗时与跳过文件。",
          "使用 rem-graph status . 检查索引与 WAL 状态，并用 rem-graph mcp list（或 rem-graph http status）查看运行中的 MCP 服务。",
          "使用 rem-graph layers <project> 检查 Layer-Lens 父子分支挂载关系。",
          "在编码助手接入指南中核对 Claude Code、Cursor、Codex 与 OpenCode 的 MCP 配置路径。",
        ],
        cta: { label: "打开故障排查文档 →", href: "/docs/reference/troubleshooting" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["常见现象", "首选本机检查", "参考文档"],
          rows: [
            [
              { text: "Agent 看不到 MCP 工具", strong: true },
              { code: "rem-graph install" },
              { text: "接入编码助手" },
            ],
            [
              { text: "缺少符号或语法边界问题", strong: true },
              { code: "rem-graph index . --debug" },
              { text: "故障排查" },
            ],
            [
              { text: "子工作树视图未同步", strong: true },
              { code: "rem-graph layers ." },
              { text: "Layer-Lens" },
            ],
            [
              { text: "PR 业务流校验失败", strong: true },
              { code: "rem-graph flows check" },
              { text: "CLI 参考" },
            ],
          ],
          note: "所有诊断命令均离线执行，零外部网络请求。",
        },
      },
      {
        eyebrow: "支持渠道",
        title: "针对缺陷反馈、团队落地与安全披露选择对应渠道",
        description:
          "无论是反馈 tree-sitter 语法边界、规划大型单仓 Layer-Lens 部署，还是披露安全漏洞，每个渠道均直达核心维护者。",
        bullets: [
          "公开缺陷与新语言提取器需求请提交至 GitHub Issues，并附带 rem-graph --version 输出。",
          "大型单仓落地与团队工作流咨询可通过联系维护者页面提交。",
          "安全漏洞请遵循 SECURITY.md 中的负责任披露流程。",
          "架构与数据模型文档完全公开，团队可自主审计或在本地打补丁。",
        ],
        cta: { label: "联系维护者 →", href: "/contact-us" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "agentic-mcp-worktrees",
          alt: "RemGraph 确定性 CLI 与 MCP 架构，支持工程师在本地直接复现 Agent 查询",
          caption: "提交 Issue 前可通过 CLI 在本机确定性复现任意编码助手查询。",
        },
      },
    ],
    cards: {
      eyebrow: "支持路径",
      title: "三条公开渠道——文档零付费墙",
      description: "所有指南、基准脚本与故障排查手册均完全公开。",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "自助文档",
          title: "文档、FAQ 与故障排查",
          desc: "涵盖 15+ 编码助手接入步骤、CLI/MCP 参考以及 JSONL 调试参数说明。",
        },
        {
          tag: "开源社区",
          title: "GitHub Issues 与版本发布",
          desc: "跟踪解析器修复、新语言需求、SHA-256 发行说明与可复现缺陷报告。",
        },
        {
          tag: "团队与安全",
          title: "维护者与安全响应渠道",
          desc: "团队单仓部署可通过 /contact-us 沟通，安全问题请参考 SECURITY.md。",
        },
      ],
    },
    faq: {
      eyebrow: "常见问题",
      title: "支持与排障问答",
      items: [
        {
          question: "提交缺陷报告时附带哪些信息能最快定位问题？",
          answer:
            "请提供 rem-graph --version、操作系统/架构、触发问题的 CLI 或 MCP 命令，以及最小复现片段（或脱敏后的 --debug-log 节选）。",
        },
        {
          question: "RemGraph 会自动收集遥测或崩溃日志吗？",
          answer:
            "绝不会。RemGraph 零遥测、零自动崩溃上传，仅在你显式传入 --debug 或 --debug-log 时在本机生成诊断日志。",
        },
        {
          question: "如何申请支持新的编程语言或框架？",
          answer: "在 GitHub Issues 或联系页面提供示例源码与期望提取的符号/调用边模式即可。",
        },
      ],
    },
    cta: {
      eyebrow: "需要帮助？",
      title: "与 RemGraph 开发者直接沟通",
      subtitle: "可复现缺陷请提交 GitHub Issue，团队部署咨询请使用联系表单。",
      primaryCta: { label: "联系维护者", href: "/contact-us" },
      secondaryCta: { label: "查看常见问题", href: "/docs/reference/faq" },
    },
  },

  vi: {
    slug: "support",
    hero: {
      eyebrow: "HỖ TRỢ KỸ THUẬT REMGRAPH · KỸ SƯ TRỰC TIẾP",
      title: "Hỗ trợ kỹ thuật trực tiếp, chẩn đoán cục bộ và theo dõi issue công khai.",
      subtitle:
        "RemGraph chạy 100% cục bộ dưới giấy phép MIT. Xử lý sự cố lập chỉ mục, cấu hình MCP stdio/HTTP hoặc worktree Layer-Lens bằng log debug tích hợp, tài liệu tái lập và kênh bảo trì trực tiếp trên GitHub.",
      primaryCta: { label: "Mở GitHub Issues", href: `${REPO_URL}/issues`, external: true },
      secondaryCta: { label: "Đọc hướng dẫn xử lý sự cố", href: "/docs/reference/troubleshooting" },
      theme: "dark",
      visual: {
        kind: "code",
        blocks: [
          {
            id: "sup-diag",
            title: "Chẩn đoán cục bộ & log JSONL tích hợp",
            code: SUPPORT_DIAG_CLI,
          },
        ],
        note: "Mọi lệnh chẩn đoán chạy ngoại tuyến trên máy cục bộ — bạn toàn quyền chọn đoạn log đã ẩn thông tin để đính kèm issue.",
      },
    },
    stats: [
      { value: "MIT OSS", label: "Mã nguồn minh bạch & issue tracker công khai" },
      { value: "1:1 CLI/MCP", label: "Tái lập mọi truy vấn của agent ngay trên terminal" },
      { value: "--debug-log", label: "Ghi log chẩn đoán lập chỉ mục dạng JSONL" },
      { value: "0 telemetry", label: "Không tự động gửi báo cáo lỗi hay telemetry" },
    ],
    splits: [
      {
        eyebrow: "TỰ CHẨN ĐOÁN CỤC BỘ",
        title: "Khoanh vùng lỗi parser, daemon hoặc MCP trong vài phút",
        description:
          "Vì CLI và MCP dùng chung một động cơ truy vấn SQLite/FTS5 xác định, mọi sự cố của coding agent đều có thể tái lập trực tiếp trong shell mà không cần chờ hàng đợi ticket SaaS.",
        bullets: [
          "Chạy rem-graph sync . --debug hoặc rem-graph index . --debug-log /tmp/rem-graph-index.jsonl để ghi thời gian phân tích và tệp bị bỏ qua.",
          "Kiểm tra trạng thái index/WAL bằng rem-graph status . và các tiến trình MCP đang chạy bằng rem-graph mcp list (hoặc rem-graph http status).",
          "Kiểm tra cấu trúc nhánh cha/con Layer-Lens bằng rem-graph layers <project>.",
          "Đối chiếu đường dẫn cấu hình MCP cho Claude Code, Cursor, Codex và OpenCode trong Hướng dẫn Agents.",
        ],
        cta: { label: "Mở tài liệu xử lý sự cố →", href: "/docs/reference/troubleshooting" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Triệu chứng", "Lệnh kiểm tra đầu tiên", "Tài liệu tham khảo"],
          rows: [
            [
              { text: "Agent không thấy công cụ MCP", strong: true },
              { code: "rem-graph install" },
              { text: "Hướng dẫn Agents" },
            ],
            [
              { text: "Thiếu symbol hoặc biên cú pháp", strong: true },
              { code: "rem-graph index . --debug" },
              { text: "Xử lý sự cố" },
            ],
            [
              { text: "Worktree con chưa đồng bộ", strong: true },
              { code: "rem-graph layers ." },
              { text: "Layer-Lens" },
            ],
            [
              { text: "Flow bị lệch trên pull request", strong: true },
              { code: "rem-graph flows check" },
              { text: "Tham chiếu CLI" },
            ],
          ],
          note: "Mọi lệnh chẩn đoán chạy hoàn toàn ngoại tuyến, không kết nối mạng.",
        },
      },
      {
        eyebrow: "KÊNH HỖ TRỢ",
        title: "Chọn đúng kênh cho báo lỗi, triển khai đội ngũ hoặc báo cáo bảo mật",
        description:
          "Dù bạn báo cáo trường hợp biên grammar tree-sitter, triển khai Layer-Lens cho monorepo lớn hay phản hồi bảo mật, mỗi kênh đều kết nối trực tiếp nhóm bảo trì.",
        bullets: [
          "Lỗi công khai và đề xuất bộ trích xuất ngôn ngữ mới gửi qua GitHub Issues kèm kết quả rem-graph --version.",
          "Yêu cầu trao đổi triển khai monorepo gửi qua trang Liên hệ nhóm bảo trì.",
          "Báo cáo lỗ hổng bảo mật thực hiện theo quy trình công bố có trách nhiệm tại SECURITY.md.",
          "Tài liệu kiến trúc và mô hình dữ liệu mở hoàn toàn để đội ngũ tự kiểm toán hoặc vá cục bộ.",
        ],
        cta: { label: "Liên hệ nhóm bảo trì →", href: "/contact-us" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "agentic-mcp-worktrees",
          alt: "Kiến trúc CLI và MCP xác định của RemGraph cho phép kỹ sư tái lập truy vấn agent cục bộ",
          caption: "Tái lập xác định mọi truy vấn của coding agent bằng CLI trước khi mở issue.",
        },
      },
    ],
    cards: {
      eyebrow: "CÁC KÊNH HỖ TRỢ",
      title: "Ba kênh công khai — không rào chắn tài liệu",
      description: "Toàn bộ hướng dẫn, kịch bản benchmark và sổ tay xử lý sự cố đều mở công khai.",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "TỰ TRA CỨU",
          title: "Tài liệu, FAQ & Xử lý sự cố",
          desc: "Hướng dẫn cài đặt cho 15+ agent, tham chiếu CLI/MCP và cờ debug JSONL.",
        },
        {
          tag: "CỘNG ĐỒNG OSS",
          title: "GitHub Issues & Releases",
          desc: "Theo dõi bản vá parser, yêu cầu ngôn ngữ mới, ghi chú phát hành SHA-256 và báo lỗi tái lập.",
        },
        {
          tag: "ĐỘI NGŨ & BẢO MẬT",
          title: "Kênh bảo trì & Bảo mật",
          desc: "Trao đổi triển khai monorepo qua /contact-us hoặc báo cáo bảo mật riêng qua SECURITY.md.",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP",
      title: "Giải đáp về hỗ trợ & xử lý sự cố",
      items: [
        {
          question: "Cần cung cấp thông tin gì để nhóm bảo trì xử lý báo lỗi nhanh nhất?",
          answer:
            "Hãy đính kèm kết quả rem-graph --version, hệ điều hành/kiến trúc CPU, lệnh CLI hoặc MCP gặp lỗi và đoạn mã tái lập tối giản (hoặc trích đoạn --debug-log đã ẩn thông tin).",
        },
        {
          question: "RemGraph có tự động thu thập telemetry hay crash dump không?",
          answer:
            "Không bao giờ. RemGraph không có telemetry và không tự gửi báo cáo lỗi. Log chẩn đoán chỉ được tạo cục bộ khi bạn truyền --debug hoặc --debug-log.",
        },
        {
          question: "Làm sao đề xuất hỗ trợ thêm ngôn ngữ lập trình hoặc framework mới?",
          answer:
            "Mở GitHub Issue hoặc dùng trang Liên hệ kèm tệp mã mẫu và các mẫu symbol/cạnh gọi cần trích xuất.",
        },
      ],
    },
    cta: {
      eyebrow: "CẦN HỖ TRỢ?",
      title: "Trao đổi trực tiếp với những người xây dựng RemGraph",
      subtitle:
        "Mở GitHub issue cho lỗi có thể tái lập hoặc gửi biểu mẫu liên hệ cho triển khai đội ngũ.",
      primaryCta: { label: "Liên hệ nhóm bảo trì", href: "/contact-us" },
      secondaryCta: { label: "Xem FAQ", href: "/docs/reference/faq" },
    },
  },
};
