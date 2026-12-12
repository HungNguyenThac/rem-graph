import type { LocalizedProductPage } from "../product-types";

const ENTERPRISE_LAYER_LENS_CLI = `# 1. Index the canonical main worktree once
rem-graph init ~/src/monorepo

# 2. Spin up isolated 3.0 MiB delta layers per agent or feature branch
rem-graph init ~/src/monorepo-agent-a --parent ~/src/monorepo
rem-graph init ~/src/monorepo-agent-b --parent ~/src/monorepo

# 3. Verify branch layers and prune merged branches
rem-graph layers ~/src/monorepo
rem-graph layers prune --merged -p ~/src/monorepo`;

const ENTERPRISE_CI_GATE_CLI = `# Verify git-tracked business flows in CI (zero network, exit non-zero on drift)
rem-graph sync ~/src/monorepo
rem-graph flows check -p ~/src/monorepo

# Inspect index status & transitive impact on local SQLite/FTS5 storage
rem-graph status ~/src/monorepo
rem-graph impact checkout_order -p ~/src/monorepo-agent-a --depth 2`;

export const ENTERPRISE_DATA: LocalizedProductPage = {
  en: {
    slug: "enterprise",
    hero: {
      eyebrow: "REMGRAPH FOR TEAMS & MONOREPOS · FLAGSHIP: LAYER-LENS",
      title: "Multi-agent monorepo scale. Air-gapped by architecture.",
      subtitle:
        "Built for engineering teams running parallel AI coding agents on large repositories. Layer-Lens shares one main SQLite/FTS5 index and attaches 3.0 MiB branch-isolated overlays in 8.1 s — with zero cloud egress, zero LLM calls, and deterministic CI flow gates.",
      primaryCta: { label: "Install RemGraph (MIT)", href: "/download" },
      secondaryCta: { label: "Talk to Maintainers", href: "/contact-us" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "layer-lens-isolation",
        alt: "Layer-Lens multi-worktree architecture showing one shared main SQLite/FTS5 store with 3.0 MiB branch-isolated overlays for parallel agents",
        caption:
          "Flagship capability: Layer-Lens isolates every agent worktree on a 3.0 MiB delta layer over one shared main index.",
      },
    },
    stats: [
      { value: "3.0 MiB", label: "Layer-Lens delta per branch (980× smaller)" },
      { value: "8.1 s", label: "Child worktree attach on 39,451-file repo" },
      { value: "0 bytes", label: "Source code or telemetry sent off-machine" },
      { value: "10 ms p50", label: "Branch-isolated callers latency" },
    ],
    splits: [
      {
        eyebrow: "FLAGSHIP · LAYER-LENS FOR PARALLEL AGENTS",
        title: "One shared main index across every worktree and coding agent",
        description:
          "Cloning multi-gigabyte indexes for every git worktree burns disk I/O and stalls multi-agent workflows. Layer-Lens indexes main once (2,949 MiB on a 39,451-file monorepo) and attaches each feature or agent worktree in 8.1 s with a 3.0 MiB overlay — 980× smaller.",
        bullets: [
          "True branch isolation: callers and impact in Worktree B never leak into main or sibling agent branches.",
          "Supports chained branch hierarchies (main → buffer/<feature> → ticket/<feature>/<id>) for release trains.",
          "Root safety guard prevents uncommitted edits on main from contaminating active child layers.",
          "Automatic pause/retry during git merge and rebase, plus one-command cleanup with layers prune --merged.",
        ],
        cta: { label: "Explore Layer-Lens Deep Dive →", href: "/layer-lens" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Enterprise Metric", "Full Index (main)", "Layer-Lens Child Overlay"],
          rows: [
            [
              { text: "Attach / creation time", strong: true },
              { text: "261 s" },
              { text: "8.1 s", strong: true },
            ],
            [
              { text: "Disk footprint added", strong: true },
              { text: "2,949 MiB" },
              { text: "3.0 MiB (980× smaller)", strong: true },
            ],
            [{ text: "Peak RSS", strong: true }, { text: "1.4 GiB" }, { text: "391 MiB" }],
            [{ text: "callers p50 latency", strong: true }, { text: "10 ms" }, { text: "10 ms" }],
            [{ text: "Unchanged sync", strong: true }, { text: "incremental" }, { text: "1.5 s" }],
          ],
          note: "Measured on Apple Silicon (12 cores, 48 GB) across a 39,451-file monorepo (20,039 indexed source files, 20 changed files).",
        },
      },
      {
        eyebrow: "AIR-GAPPED PRIVACY & ZERO EGRESS",
        title: "Strict local-first security for regulated and air-gapped teams",
        description:
          "RemGraph is a single static Rust binary backed by local SQLite/FTS5. No SaaS control plane, no cloud vector database, no telemetry beacons, and no outbound LLM API calls — ever.",
        bullets: [
          "Works completely offline in air-gapped networks; optional 32 MB static embedding model caches locally once.",
          "Release binaries are verified via SHA-256 checksums or built deterministically from source with cargo install --locked.",
          "MIT licensed with full source auditability — zero vendor lock-in or per-seat indexing taxes.",
          "Shared local daemon keeps background sync responsive while bounding memory on developer workstations.",
        ],
        cta: { label: "Read Privacy Architecture →", href: "/docs/privacy" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            { id: "ent-ll", title: "Multi-agent worktree setup", code: ENTERPRISE_LAYER_LENS_CLI },
          ],
          note: "All index data remains on local disk in SQLite WAL files — nothing crosses the network boundary.",
        },
      },
      {
        eyebrow: "CI FLOW GATES & GOVERNANCE",
        title: "Catch architectural drift and broken business flows before merge",
        description:
          "Store domain terms and critical business flows in git. Inspect observed call evidence between steps with rem-graph flows show, and run rem-graph flows check in CI to fail on missing or ambiguous declared step symbols.",
        bullets: [
          "Deterministic verification: identical inputs produce identical graph edges and CI pass/fail results.",
          "Git-tracked Terms & Flows review cleanly in pull requests alongside code changes.",
          "Combine with impact and callers queries to scope regression tests and code-owner reviews.",
          "Covers 38 language extractors including TypeScript, Rust, Python, Go, Java, C#, C/C++, PHP, Ruby, Swift, Kotlin, and Godot.",
        ],
        cta: { label: "See CI & Flow Tracing Workflow →", href: "/execution-flow-tracing" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "ent-ci",
              title: "Deterministic CI flow check & daemon",
              code: ENTERPRISE_CI_GATE_CLI,
            },
          ],
          note: "Runs in any Linux, macOS, or Windows CI runner with zero cloud credentials required.",
        },
      },
    ],
    cards: {
      eyebrow: "PRODUCTION READINESS",
      title: "Designed for real monorepo constraints",
      description:
        "Every team capability ships in the open-source MIT binary today — no proprietary fork required.",
      theme: "surface",
      cols: 3,
      items: [
        {
          tag: "MULTI-AGENT",
          title: "15+ Coding Agents, One Graph",
          desc: "Serve Claude Code, Cursor, Codex, OpenCode, Copilot, and Zed over MCP stdio or HTTP from the same deterministic store.",
        },
        {
          tag: "ZERO EGRESS",
          title: "Air-Gapped & Audit-Ready",
          desc: "No cloud ingestion pipelines, no third-party data retention, and reproducible builds from MIT-licensed Rust source.",
        },
        {
          tag: "GOVERNANCE",
          title: "Git-Native Team Memory",
          desc: "Commit domain terms and critical business flows with your repo so new engineers and agents inherit verified context.",
        },
      ],
    },
    faq: {
      eyebrow: "FAQ",
      title: "Enterprise & team deployment questions",
      items: [
        {
          question: "Is Layer-Lens available in the MIT open-source release?",
          answer:
            "Yes. Layer-Lens, the local SQLite/FTS5 engine, MCP server, Browser Viewer, Terms Gate, and CI flow checks are all included in the MIT-licensed RemGraph binary.",
        },
        {
          question: "Can RemGraph run in a completely air-gapped environment?",
          answer:
            "Yes. RemGraph makes zero network requests during indexing, syncing, querying, or MCP serving. You can build from source or distribute SHA-256 verified archives internally.",
        },
        {
          question: "How does RemGraph handle 5+ parallel AI agents working on the same monorepo?",
          answer:
            "Each agent runs in its own git worktree attached to the shared main index via rem-graph init <worktree> --parent <main>. Each overlay takes ~3.0 MiB and isolates branch edits while sharing unchanged main symbols.",
        },
        {
          question:
            "How can our team contact maintainers for deployment guidance or custom language support?",
          answer:
            "Use the Contact page or open a GitHub Discussion / Issue with your repository profile, language stack, and workflow goals.",
        },
      ],
    },
    cta: {
      eyebrow: "DEPLOY LOCALLY TODAY",
      title: "Roll out Layer-Lens across your monorepo in minutes",
      subtitle:
        "Single MIT binary. Zero cloud setup. Verified 3.0 MiB branch isolation for every developer and coding agent.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Contact Maintainers", href: "/contact-us" },
    },
  },

  zh: {
    slug: "enterprise",
    hero: {
      eyebrow: "面向团队与大型单仓 · 旗舰特性：LAYER-LENS",
      title: "多 Agent 单仓规模化。架构级离线隔离。",
      subtitle:
        "专为在大型仓库中并行运行多 AI 编码助手的工程团队打造。Layer-Lens 共享一份 main 分支 SQLite/FTS5 索引，8.1 s 挂载 3.0 MiB 分支隔离增量层——零云端外发、零 LLM 调用、支持确定性 CI 流程门禁。",
      primaryCta: { label: "安装 RemGraph (MIT)", href: "/download" },
      secondaryCta: { label: "联系维护者", href: "/contact-us" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "layer-lens-isolation",
        alt: "Layer-Lens 多工作树隔离架构图：共享一份 main SQLite/FTS5 索引与 3.0 MiB 分支增量层",
        caption:
          "旗舰能力：Layer-Lens 在共享 main 索引之上为每个 Agent 工作树提供 3.0 MiB 分支隔离增量层。",
      },
    },
    stats: [
      { value: "3.0 MiB", label: "每分支 Layer-Lens 增量层（缩小 980×）" },
      { value: "8.1 s", label: "39,451 文件单仓挂载子工作树耗时" },
      { value: "0 字节", label: "离开本机的源码或遥测数据" },
      { value: "10 ms p50", label: "分支隔离 callers 查询延迟" },
    ],
    splits: [
      {
        eyebrow: "旗舰特性 · 多 AGENT 并行 LAYER-LENS",
        title: "所有工作树与编码助手共享一份主干索引",
        description:
          "为每个 git worktree 复制数 GB 索引会拖垮磁盘 I/O 与多 Agent 吞吐。Layer-Lens 对 main 仅建库一次（39,451 文件单仓约 2,949 MiB），子工作树通过 init --parent 在 8.1 s 内挂载，仅增加 3.0 MiB——体积缩小 980×。",
        bullets: [
          "严格分支隔离：工作树 B 中的 callers 与 impact 变更绝不污染 main 或其他并行分支。",
          "支持链式层级（main → buffer/<feature> → ticket/<feature>/<id>），贴合发布列车流程。",
          "主干保护守卫：存在子层时，main 上的未提交草稿不会破坏子工作树视图。",
          "git merge / rebase 期间自动暂停与重试，合并后一条命令 layers prune --merged 清理。",
        ],
        cta: { label: "深入了解 Layer-Lens →", href: "/layer-lens" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["团队关键指标", "主干完整索引 (main)", "Layer-Lens 分支增量层"],
          rows: [
            [
              { text: "创建 / 挂载耗时", strong: true },
              { text: "261 s" },
              { text: "8.1 s", strong: true },
            ],
            [
              { text: "新增磁盘占用", strong: true },
              { text: "2,949 MiB" },
              { text: "3.0 MiB (缩小 980×)", strong: true },
            ],
            [{ text: "峰值 RSS 内存", strong: true }, { text: "1.4 GiB" }, { text: "391 MiB" }],
            [{ text: "callers p50 延迟", strong: true }, { text: "10 ms" }, { text: "10 ms" }],
            [{ text: "无变更同步耗时", strong: true }, { text: "增量扫描" }, { text: "1.5 s" }],
          ],
          note: "Apple Silicon（12 核，48 GB）实测：39,451 文件单仓（20,039 索引源码文件，子分支变更 20 文件）。",
        },
      },
      {
        eyebrow: "离线隐私与零外发",
        title: "面向强合规与离线内网团队的本机优先安全架构",
        description:
          "RemGraph 是单文件 Rust 二进制程序，底层采用本机 SQLite/FTS5。无 SaaS 控制面、无云端向量库、无遥测上报、也绝不发起外部 LLM API 调用。",
        bullets: [
          "支持完全断网环境运行；可选 32 MB 静态向量模型仅需本机缓存一次。",
          "发行包提供 SHA-256 校验，亦可通过 cargo install --locked 从源码确定性编译。",
          "MIT 开源协议，代码完全可审计——无供应商锁定或按席位索引计费。",
          "共享本机守护进程保持增量同步低延迟，同时约束开发机内存占用。",
        ],
        cta: { label: "阅读本机隐私说明 →", href: "/docs/privacy" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            { id: "ent-ll", title: "多 Agent 工作树初始化", code: ENTERPRISE_LAYER_LENS_CLI },
          ],
          note: "全部索引数据保留在本机 SQLite WAL 文件中，不跨网络边界传输任何字节。",
        },
      },
      {
        eyebrow: "CI 流程门禁与架构治理",
        title: "在合并前拦截架构漂移与业务链路断裂",
        description:
          "将领域术语与核心业务流程以 git 文件纳入版本控制。用 rem-graph flows show 查看步骤间的实测调用证据，并在 CI 中运行 rem-graph flows check，自动拦截缺失或歧义的声明步骤。",
        bullets: [
          "确定性校验：相同代码输入始终产出一致的图谱边与 CI 通过/失败结果。",
          "Terms 与 Flows 随代码 PR 一起评审，避免文档与实现长期脱节。",
          "结合 impact 与 callers 查询，精准圈定回归测试范围与代码评审人。",
          "内置 38 种语言提取器，覆盖 TypeScript、Rust、Python、Go、Java、C#、C/C++、PHP、Ruby、Swift、Kotlin 与 Godot。",
        ],
        cta: { label: "查看执行流追踪方案 →", href: "/execution-flow-tracing" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            { id: "ent-ci", title: "确定性 CI 流程门禁与守护进程", code: ENTERPRISE_CI_GATE_CLI },
          ],
          note: "可在任意 Linux、macOS 或 Windows CI Runner 中离线执行，无需云端密钥。",
        },
      },
    ],
    cards: {
      eyebrow: "生产级就绪",
      title: "为真实大型单仓约束而设计",
      description: "所有团队级能力现已全部包含在 MIT 开源二进制中，无需闭源分支。",
      theme: "surface",
      cols: 3,
      items: [
        {
          tag: "多 AGENT",
          title: "15+ 编码助手共用同一图谱",
          desc: "通过 MCP stdio 或 HTTP 为 Claude Code、Cursor、Codex、OpenCode、Copilot 与 Zed 提供确定性查询。",
        },
        {
          tag: "零外发",
          title: "离线内网与安全审计友好",
          desc: "无云端代码摄取管道，无第三方数据留存，支持从 MIT Rust 源码复现构建。",
        },
        {
          tag: "架构治理",
          title: "Git 原生团队代码记忆",
          desc: "将业务术语与关键调用流随仓库提交，让新成员与 AI 助手开箱获得已验证上下文。",
        },
      ],
    },
    faq: {
      eyebrow: "常见问题",
      title: "团队与企业部署问答",
      items: [
        {
          question: "Layer-Lens 是否已包含在 MIT 开源版本中？",
          answer:
            "是的。Layer-Lens、本机 SQLite/FTS5 引擎、MCP 服务、浏览器查看器、Terms Gate 与 CI 流程校验全部包含在 MIT 开源二进制中。",
        },
        {
          question: "RemGraph 能在完全断网的内网环境中运行吗？",
          answer:
            "可以。索引、同步、查询与 MCP 服务全程零网络请求；内部可直接分发带 SHA-256 校验的发行包或从源码编译。",
        },
        {
          question: "5 个以上 AI Agent 并行操作同一单仓时如何避免冲突？",
          answer:
            "每个 Agent 使用独立 git worktree 并执行 rem-graph init <worktree> --parent <main> 挂载到共享主干索引。每个增量层仅约 3.0 MiB，分支变更彼此完全隔离。",
        },
        {
          question: "团队如何联系维护者咨询部署或新语言支持？",
          answer:
            "请访问联系页面，或在 GitHub Discussions / Issues 提交仓库规模、技术栈与工作流需求。",
        },
      ],
    },
    cta: {
      eyebrow: "立即在团队落地",
      title: "几分钟内为你的大型单仓启用 Layer-Lens",
      subtitle: "单一 MIT 二进制，零云端配置，为每位开发者与 AI 助手提供 3.0 MiB 分支隔离。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "联系维护者", href: "/contact-us" },
    },
  },

  vi: {
    slug: "enterprise",
    hero: {
      eyebrow: "REMGRAPH CHO ĐỘI NGŨ & MONOREPO · TÍNH NĂNG FLAGSHIP: LAYER-LENS",
      title: "Quy mô đa agent cho monorepo. Cô lập air-gapped từ kiến trúc.",
      subtitle:
        "Thiết kế cho đội ngũ kỹ sư chạy song song nhiều AI coding agent trên kho mã lớn. Layer-Lens chia sẻ một chỉ mục SQLite/FTS5 của main và gắn lớp overlay tách nhánh 3.0 MiB trong 8.1 s — không gửi dữ liệu ra cloud, không gọi LLM, kèm cổng kiểm tra CI flow xác định.",
      primaryCta: { label: "Cài đặt RemGraph (MIT)", href: "/download" },
      secondaryCta: { label: "Liên hệ nhóm bảo trì", href: "/contact-us" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "layer-lens-isolation",
        alt: "Kiến trúc đa worktree Layer-Lens với một kho SQLite/FTS5 chung trên main và lớp delta 3.0 MiB tách nhánh cho từng agent",
        caption:
          "Tính năng flagship: Layer-Lens cô lập từng worktree agent trên lớp delta 3.0 MiB phía trên một chỉ mục main chung.",
      },
    },
    stats: [
      { value: "3.0 MiB", label: "Lớp delta Layer-Lens mỗi nhánh (nhỏ hơn 980×)" },
      { value: "8.1 s", label: "Gắn worktree con trên monorepo 39,451 tệp" },
      { value: "0 byte", label: "Mã nguồn hoặc telemetry gửi ra ngoài máy" },
      { value: "10 ms p50", label: "Độ trễ callers tách nhánh" },
    ],
    splits: [
      {
        eyebrow: "FLAGSHIP · LAYER-LENS CHO ĐA AGENT SONG SONG",
        title: "Một chỉ mục main dùng chung cho mọi worktree và coding agent",
        description:
          "Sao chép chỉ mục hàng gigabyte cho mỗi git worktree làm nghẽn đĩa và chậm quy trình đa agent. Layer-Lens đánh chỉ mục main một lần (2,949 MiB trên monorepo 39,451 tệp) và gắn từng worktree nhánh tính năng trong 8.1 s chỉ tốn 3.0 MiB — nhỏ hơn 980×.",
        bullets: [
          "Tách nhánh thực sự: callers và impact trong Worktree B không bao giờ rò rỉ sang main hay nhánh anh em.",
          "Hỗ trợ phân tầng chuỗi (main → buffer/<feature> → ticket/<feature>/<id>) cho quy trình release train.",
          "Cơ chế bảo vệ root ngăn sửa đổi chưa commit trên main làm hỏng các lớp con đang hoạt động.",
          "Tự động tạm dừng/thử lại khi git merge hoặc rebase, dọn sạch nhanh với layers prune --merged.",
        ],
        cta: { label: "Xem chi tiết Layer-Lens →", href: "/layer-lens" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Chỉ số đội ngũ", "Chỉ mục đầy đủ (main)", "Lớp con Layer-Lens"],
          rows: [
            [
              { text: "Thời gian tạo / gắn", strong: true },
              { text: "261 s" },
              { text: "8.1 s", strong: true },
            ],
            [
              { text: "Dung lượng đĩa tăng thêm", strong: true },
              { text: "2,949 MiB" },
              { text: "3.0 MiB (nhỏ hơn 980×)", strong: true },
            ],
            [
              { text: "RAM đỉnh (Peak RSS)", strong: true },
              { text: "1.4 GiB" },
              { text: "391 MiB" },
            ],
            [{ text: "Độ trễ callers p50", strong: true }, { text: "10 ms" }, { text: "10 ms" }],
            [
              { text: "Đồng bộ không đổi", strong: true },
              { text: "incremental" },
              { text: "1.5 s" },
            ],
          ],
          note: "Đo trên Apple Silicon (12 nhân, 48 GB) với monorepo 39,451 tệp (20,039 tệp mã nguồn, 20 tệp thay đổi trên nhánh con).",
        },
      },
      {
        eyebrow: "QUYỀN RIÊNG TƯ AIR-GAPPED & KHÔNG EGRESS",
        title: "Bảo mật cục bộ nghiêm ngặt cho đội ngũ có yêu cầu tuân thủ cao",
        description:
          "RemGraph là một tệp nhị phân Rust duy nhất chạy trên SQLite/FTS5 cục bộ. Không SaaS control plane, không vector database đám mây, không telemetry và không gọi LLM API ra ngoài.",
        bullets: [
          "Hoạt động hoàn toàn ngoại tuyến trong mạng air-gapped; mô hình nhúng tĩnh 32 MB tùy chọn chỉ cần cache cục bộ một lần.",
          "Tệp phát hành có kiểm tra SHA-256 hoặc biên dịch xác định từ mã nguồn với cargo install --locked.",
          "Giấy phép MIT minh bạch hoàn toàn — không khóa nhà cung cấp hay phí đánh chỉ mục theo đầu người.",
          "Daemon cục bộ dùng chung giữ đồng bộ nền mượt mà đồng thời kiểm soát bộ nhớ máy trạm.",
        ],
        cta: { label: "Đọc kiến trúc quyền riêng tư →", href: "/docs/privacy" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            { id: "ent-ll", title: "Thiết lập worktree đa agent", code: ENTERPRISE_LAYER_LENS_CLI },
          ],
          note: "Toàn bộ dữ liệu chỉ mục nằm trong tệp SQLite WAL cục bộ — không có byte nào rời khỏi máy.",
        },
      },
      {
        eyebrow: "CỔNG KIỂM TRA CI FLOW & QUẢN TRỊ",
        title: "Phát hiện lệch kiến trúc và đứt gãy luồng nghiệp vụ trước khi merge",
        description:
          "Lưu thuật ngữ miền và luồng nghiệp vụ trọng yếu trực tiếp trong git. Xem bằng chứng cạnh gọi thực tế giữa các bước bằng rem-graph flows show và chạy rem-graph flows check trong CI để chặn các bước bị thiếu hoặc nhập nhằng.",
        bullets: [
          "Xác minh xác định: cùng mã nguồn luôn cho cùng cạnh đồ thị và kết quả CI pass/fail.",
          "Terms & Flows theo dõi bằng git giúp review trực tiếp trong pull request cùng thay đổi mã.",
          "Kết hợp impact và callers để khoanh vùng kiểm thử hồi quy và người duyệt mã chính xác.",
          "Hỗ trợ 38 bộ trích xuất ngôn ngữ gồm TypeScript, Rust, Python, Go, Java, C#, C/C++, PHP, Ruby, Swift, Kotlin và Godot.",
        ],
        cta: { label: "Xem quy trình truy vết luồng →", href: "/execution-flow-tracing" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "ent-ci",
              title: "Cổng kiểm tra CI flow xác định & daemon",
              code: ENTERPRISE_CI_GATE_CLI,
            },
          ],
          note: "Chạy ngoại tuyến trên mọi CI runner Linux, macOS hoặc Windows mà không cần khóa đám mây.",
        },
      },
    ],
    cards: {
      eyebrow: "SẴN SÀNG CHO SẢN XUẤT",
      title: "Thiết kế cho giới hạn thực tế của monorepo",
      description:
        "Mọi tính năng cho đội ngũ đều có sẵn trong bản phát hành mã nguồn mở MIT hôm nay.",
      theme: "surface",
      cols: 3,
      items: [
        {
          tag: "ĐA AGENT",
          title: "15+ Coding Agent, Một Đồ Thị",
          desc: "Phục vụ Claude Code, Cursor, Codex, OpenCode, Copilot và Zed qua MCP stdio hoặc HTTP từ cùng một kho xác định.",
        },
        {
          tag: "KHÔNG EGRESS",
          title: "Air-Gapped & Sẵn Sàng Kiểm Toán",
          desc: "Không đường ống đẩy mã lên đám mây, không lưu giữ dữ liệu bên thứ ba, biên dịch tái lập từ mã Rust MIT.",
        },
        {
          tag: "QUẢN TRỊ",
          title: "Bộ Nhớ Đội Ngũ Gắn Git",
          desc: "Commit thuật ngữ miền và luồng nghiệp vụ cùng repo để kỹ sư mới và agent thừa hưởng ngữ cảnh đã kiểm chứng.",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP",
      title: "Giải đáp về triển khai cho đội ngũ & doanh nghiệp",
      items: [
        {
          question: "Layer-Lens có nằm trong bản mã nguồn mở MIT không?",
          answer:
            "Có. Layer-Lens, lõi SQLite/FTS5 cục bộ, máy chủ MCP, trình xem Browser Viewer, Terms Gate và kiểm tra CI flow đều có trong bản MIT.",
        },
        {
          question: "RemGraph có chạy được trong mạng air-gapped hoàn toàn không?",
          answer:
            "Có. RemGraph không thực hiện bất kỳ kết nối mạng nào khi đánh chỉ mục, đồng bộ, truy vấn hay chạy MCP. Bạn có thể biên dịch từ mã nguồn hoặc phân phối tệp lưu trữ đã kiểm tra SHA-256 trong nội bộ.",
        },
        {
          question: "RemGraph xử lý 5+ AI agent chạy song song trên cùng monorepo ra sao?",
          answer:
            "Mỗi agent chạy trên một git worktree riêng gắn vào chỉ mục main chung bằng rem-graph init <worktree> --parent <main>. Mỗi lớp delta chỉ khoảng 3.0 MiB và cô lập hoàn toàn sửa đổi giữa các nhánh.",
        },
        {
          question:
            "Đội ngũ liên hệ nhóm bảo trì như thế nào để trao đổi triển khai hoặc hỗ trợ ngôn ngữ mới?",
          answer:
            "Sử dụng trang Liên hệ hoặc mở GitHub Discussion / Issue kèm quy mô kho mã, ngôn ngữ sử dụng và nhu cầu quy trình.",
        },
      ],
    },
    cta: {
      eyebrow: "TRIỂN KHAI CỤC BỘ NGAY",
      title: "Đưa Layer-Lens vào monorepo của bạn trong vài phút",
      subtitle:
        "Một tệp nhị phân MIT duy nhất. Không cấu hình đám mây. Tách nhánh 3.0 MiB đã kiểm chứng cho mọi kỹ sư và coding agent.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Liên hệ nhóm bảo trì", href: "/contact-us" },
    },
  },
};
