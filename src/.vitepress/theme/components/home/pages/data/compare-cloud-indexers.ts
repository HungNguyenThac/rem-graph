import type { LocalizedComparePage } from "../compare-types";

const STEP_1_CMD =
  "curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh\nrem-graph init .";

const STEP_2_CMD =
  "git worktree add ../repo-feat feat/refactor\nrem-graph init ../repo-feat --parent .\nrem-graph layers";

const STEP_3_CMD = "rem-graph install --target=auto --yes --init\nrem-graph status . --json";

const PRIVACY_SNIPPET =
  "# Air-gapped & loopback-only by default\nrem-graph serve -p . --mcp\nREM_GRAPH_UI=1 rem-graph ui . --port 4747  # binds 127.0.0.1 only";

export const COMPARE_CLOUD_INDEXERS_DATA: LocalizedComparePage = {
  en: {
    slug: "compare/cloud-indexers",
    hero: {
      eyebrow: "REMGRAPH VS CLOUD CODE INDEXERS",
      title: "Your source code never leaves your machine.",
      subtitle:
        "Cloud code indexers upload proprietary repositories to remote tenants, lag behind uncommitted edits, and charge per seat. RemGraph runs 100% locally in a single MIT Rust binary — 9 ms p50 queries, 8.1 s / 3.0 MiB Layer-Lens worktrees, 0 LLM calls, and zero outbound egress.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Jump to comparison matrix", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-cloud-indexers",
        alt: "Animated comparison flow contrasting cloud code indexer source uploads and sync lag against RemGraph 100% air-gapped local SQLite/FTS5 daemon and Layer-Lens worktree overlays",
        caption:
          "Remote multi-tenant sync lag vs 100% air-gapped local RemGraph daemon (9 ms p50 · zero egress).",
      },
    },
    stats: [
      { value: "100% Local", label: "Zero source upload · zero telemetry" },
      { value: "9 ms p50", label: "Local callers & impact — no network RTT" },
      { value: "8.1 s / 3.0 MiB", label: "Instant branch-isolated Layer-Lens delta" },
      { value: "MIT · 0 LLM", label: "No per-seat lock-in or API keys" },
    ],
    matrix: {
      eyebrow: "HEAD-TO-HEAD TECHNICAL MATRIX",
      title: "RemGraph vs Cloud Code Indexers",
      description:
        "Comparing air-gapped local code intelligence against remote SaaS code indexing across privacy, branch freshness, latency, and team cost.",
      scrollHint: "Swipe horizontally to inspect the full comparison matrix →",
      criterionColLabel: "Criterion",
      remgraphColLabel: "RemGraph (100% Local)",
      alternativeColLabel: "Cloud Code Indexers",
      rows: [
        {
          criterion: "Multi-hop callers & impact",
          criterionHint: "Accurate blast radius including uncommitted edits",
          remgraph: {
            status: "yes",
            summary: "9 ms p50 over live working-tree graph",
            detail:
              "Incremental sync keeps SQLite/FTS5 call and import edges aligned with local dirty edits before you ever push a commit.",
          },
          alternative: {
            status: "partial",
            summary: "Remote snapshot with sync lag",
            detail:
              "Cloud indexers typically query pushed commits or periodic background uploads, missing local uncommitted refactors and adding network round-trip latency.",
          },
        },
        {
          criterion: "Branch / Worktree isolation",
          criterionHint: "Parallel local git worktrees and agent branches",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens: 8.1 s / 3.0 MiB per worktree",
            detail:
              "Every local git worktree mounts a lightweight MVCC delta over the shared main index (980× smaller than copying), isolating callers immediately.",
          },
          alternative: {
            status: "no",
            summary: "Only pushed remote branches indexed",
            detail:
              "Local-only feature branches and ephemeral coding-agent worktrees are invisible until pushed and re-indexed in the cloud queue.",
          },
        },
        {
          criterion: "Business vocabulary (Terms Gate)",
          criterionHint: "Versioned domain glossary shared across agents",
          remgraph: {
            status: "yes",
            summary: "17% → 96% hit rate via Git-tracked JSON",
            detail:
              "Project terms live inside .rem-graph/terms.json right beside the code — reviewed in PRs, zero vendor lock-in.",
          },
          alternative: {
            status: "no",
            summary: "Opaque SaaS ranking heuristics",
            detail:
              "Search ranking lives behind hosted proprietary heuristics with no git-tracked deterministic term-to-symbol gate.",
          },
        },
        {
          criterion: "Flow drift verification",
          criterionHint: "Enforcing architectural call chains in local & CI",
          remgraph: {
            status: "yes",
            summary: "Deterministic flows check on laptop & CI",
            detail:
              "Run rem-graph flows check -p . offline on any developer laptop or air-gapped CI runner without cloud credentials.",
          },
          alternative: {
            status: "no",
            summary: "No local flow-drift gate",
            detail:
              "SaaS code search platforms focus on repository browsing rather than local pre-commit flow verification.",
          },
        },
        {
          criterion: "Offline / local-first privacy",
          criterionHint: "Regulated industries, IP-sensitive & air-gapped repos",
          remgraph: {
            status: "yes",
            summary: "Zero egress · zero telemetry · MIT",
            detail:
              "Runs completely offline (flights, strict VPNs, air-gapped networks). Loopback-only Viewer binds 127.0.0.1 with Host/Origin checks.",
          },
          alternative: {
            status: "no",
            summary: "Requires uploading source or embeddings",
            detail:
              "Proprietary codebases must be mirrored or chunk-uploaded to third-party infrastructure, triggering security reviews and DPA overhead.",
          },
        },
        {
          criterion: "Token cost for coding agents",
          criterionHint: "Fast, deterministic MCP context per query",
          remgraph: {
            status: "yes",
            summary: "1-shot local stdio/HTTP MCP at 9 ms p50",
            detail:
              "Returns compact verbatim symbols and verified callers locally with zero cloud rate limits or per-query billing.",
          },
          alternative: {
            status: "partial",
            summary: "Rate-limited remote API calls",
            detail:
              "Remote tool calls add network latency, authentication token expiry, and usage caps across multi-agent sessions.",
          },
        },
        {
          criterion: "Cold start & RAM footprint",
          criterionHint: "Operational footprint & licensing",
          remgraph: {
            status: "yes",
            summary: "Single binary · 70–525 MiB RAM · free MIT",
            detail:
              "Zero servers to provision, zero per-seat SaaS renewals, and bounded local daemon memory across 38 language extractors.",
          },
          alternative: {
            status: "no",
            summary: "Per-seat SaaS pricing or cluster ops",
            detail:
              "Cloud plans scale cost per seat/repo; self-hosted enterprise appliances demand dedicated Kubernetes clusters and ongoing ops.",
          },
        },
      ],
      footnote:
        "All RemGraph claims reflect AS-BUILT local execution: 100% local, 0 LLM calls, 9 ms p50 callers/impact, 8.1 s / 3.0 MiB Layer-Lens delta, 70–525 MiB shared daemon RAM.",
    },
    splits: [
      {
        eyebrow: "ZERO-EGRESS SECURITY MODEL",
        title: "Pass security review on day one — because nothing leaves localhost.",
        description:
          "Engineering teams in fintech, defense, healthcare, and closed-source product orgs often wait months for cloud indexer security sign-off. RemGraph eliminates the data-egress surface entirely: one MIT Rust binary, local SQLite/FTS5 storage, stdio or 127.0.0.1 MCP, and an optional 32 MB offline model.",
        bullets: [
          "Works identically in completely air-gapped networks with zero license phone-home.",
          "Tracks dirty working-tree edits immediately via rem-graph sync without pushing WIP code.",
          "Loopback-only RemGraph Viewer enforces Host/Origin validation on 127.0.0.1.",
        ],
        pills: ["Air-Gapped Ready", "Zero Telemetry", "MIT License", "127.0.0.1 Only"],
        cta: { label: "Read Local-First Privacy →", href: "/docs/privacy" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "local-privacy",
              title: "Local stdio MCP and loopback-only Viewer",
              code: PRIVACY_SNIPPET,
            },
          ],
          note: "No accounts, no cloud tokens, no outbound telemetry, and no source code mirroring.",
        },
      },
    ],
    adoption: {
      eyebrow: "3-STEP ADOPTION",
      title: "Switch to air-gapped local code intelligence in 3 steps",
      description:
        "Install once, attach Layer-Lens to your git worktrees, and connect MCP locally without creating any cloud account.",
      theme: "dark",
      steps: [
        {
          num: "STEP 01",
          title: "Install the SHA-256 verified binary",
          description:
            "Install RemGraph and build the local SQLite/FTS5 index directly inside your repository.",
          codeTitle: "Install & index",
          code: STEP_1_CMD,
        },
        {
          num: "STEP 02",
          title: "Attach parallel worktrees via Layer-Lens",
          description:
            "Create isolated 3.0 MiB child layers on feature worktrees without uploading or copying the index.",
          codeTitle: "Mount Layer-Lens worktree",
          code: STEP_2_CMD,
        },
        {
          num: "STEP 03",
          title: "Wire local MCP & verify status",
          description:
            "Generate project-local MCP config for your coding agents and inspect index health locally.",
          codeTitle: "Local MCP setup",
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
          title: "RemGraph vs grep/ripgrep & LSP",
          desc: "Contrast multi-round text search and heavy multi-LSP cold starts against 9 ms p50 1-shot graph queries.",
          cta: "Read comparison →",
          href: "/compare/grep-lsp",
        },
        {
          tag: "COMPARE",
          title: "RemGraph vs Vector-only Code RAG",
          desc: "See why verified AST call edges + Terms Gate outperform chunk-and-embed cosine guesses.",
          cta: "Read comparison →",
          href: "/compare/vector-rag",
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
      title: "Questions about local-first RemGraph vs cloud indexers",
      items: [
        {
          question: "Does RemGraph ever phone home for telemetry, license checks, or updates?",
          answer:
            "No. RemGraph is MIT-licensed open source with zero telemetry and zero network calls during indexing, daemon operation, CLI queries, or MCP serving.",
        },
        {
          question: "What about teams working across multiple developers on the same repo?",
          answer:
            "Each developer runs RemGraph locally against their own checkout (70–525 MiB RAM), while shared team knowledge — Terms (.rem-graph/terms.json) and Business Flows — is committed right in Git so every teammate and CI runner stays in sync automatically.",
        },
        {
          question: "How fast is local indexing on a new git worktree?",
          answer:
            "With Layer-Lens, attaching a child git worktree to an existing main index takes 8.1 s and 3.0 MiB (980× smaller than duplicating the full index), with full branch isolation for callers and impact.",
        },
        {
          question: "Can we run RemGraph inside air-gapped CI pipelines?",
          answer:
            "Yes. Set REM_GRAPH_NO_DAEMON=1 in ephemeral CI containers to run rem-graph sync, rem-graph check, rem-graph terms check, and rem-graph flows check completely offline with deterministic exit codes.",
        },
      ],
    },
    cta: {
      eyebrow: "100% ON-DEVICE · MIT",
      title:
        "Keep your proprietary code on localhost — and still give agents 9 ms p50 graph intelligence.",
      subtitle: "Zero cloud upload, zero per-seat billing, zero LLM calls.",
      primaryCta: { label: "Install RemGraph", href: "/download" },
      secondaryCta: { label: "Explore Layer-Lens", href: "/layer-lens" },
    },
  },

  zh: {
    slug: "compare/cloud-indexers",
    hero: {
      eyebrow: "REMGRAPH 对比云端代码索引服务",
      title: "你的源码永远不必离开本机。",
      subtitle:
        "云端代码索引需要将私有仓库上传到远端租户，无法实时感知未提交改动，还伴随按席位计费。RemGraph 以单个 MIT Rust 二进制 100% 本机运行：9 ms p50 查询、8.1 s / 3.0 MiB Layer-Lens 工作树隔离、0 LLM 调用、零外网出站。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "查看完整对比矩阵", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-cloud-indexers",
        alt: "动态对比流程图：上方为云端代码索引上传源码、多租户队列同步延迟，下方为 RemGraph 100% 离线本机 SQLite/FTS5 守护进程与 Layer-Lens 零外传响应",
        caption: "远端多租户同步延迟对比 100% 离线本机 RemGraph 守护进程（9 ms p50 · 零外传）。",
      },
    },
    stats: [
      { value: "100% 本机", label: "零源码上传 · 零遥测上报" },
      { value: "9 ms p50", label: "本机 callers 与 impact，无网络 RTT" },
      { value: "8.1 s / 3.0 MiB", label: "秒级分支隔离 Layer-Lens 增量层" },
      { value: "MIT · 0 LLM", label: "无按席位锁定、无需云端 API Key" },
    ],
    matrix: {
      eyebrow: "核心能力逐项对比",
      title: "RemGraph 对比云端代码索引",
      description:
        "围绕合规隐私、本地未提交改动新鲜度、查询延迟与团队成本全面对比本机图谱与云端 SaaS 索引。",
      scrollHint: "左右滑动查看完整对比矩阵 →",
      criterionColLabel: "对比维度",
      remgraphColLabel: "RemGraph（100% 本机）",
      alternativeColLabel: "云端代码索引服务",
      rows: [
        {
          criterion: "多跳 callers 与影响面分析",
          criterionHint: "包含本地未提交重构的实时爆炸半径",
          remgraph: {
            status: "yes",
            summary: "基于实时工作区图谱 9 ms p50 返回",
            detail: "增量同步让 SQLite/FTS5 调用与导入边始终与本地脏改动保持一致，无需先推送提交。",
          },
          alternative: {
            status: "partial",
            summary: "远端快照存在同步延迟",
            detail:
              "云端索引多针对已推送提交或定时上传切片，无法及时反映未提交改动，且每次查询都要经过网络往返。",
          },
        },
        {
          criterion: "分支与 Git Worktree 隔离",
          criterionHint: "本地并行 Git 工作树与多 Agent 分支",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens：每工作树 8.1 s / 3.0 MiB",
            detail:
              "本地每个工作树在共享 main 索引上挂载轻量 MVCC 增量层（小 980 倍），立刻按分支隔离调用方。",
          },
          alternative: {
            status: "no",
            summary: "仅索引已推送到远端的分支",
            detail: "本地特性分支与临时编码助手工作树在推送并进入云端队列重建前不可见。",
          },
        },
        {
          criterion: "业务术语表（Terms Gate）",
          criterionHint: "随代码版本化共享的团队术语词表",
          remgraph: {
            status: "yes",
            summary: "Git 追踪 JSON 将命中率从 17% 提至 96%",
            detail: "术语表保存在仓库 .rem-graph/terms.json 中，随 PR 评审演进，零厂商锁定。",
          },
          alternative: {
            status: "no",
            summary: "云端黑盒排序启发式",
            detail: "检索排序隐藏在云端闭源服务中，缺少随仓库版本管理的确定性术语锚定层。",
          },
        },
        {
          criterion: "业务流程漂移校验",
          criterionHint: "在开发机与内网 CI 校验架构调用链",
          remgraph: {
            status: "yes",
            summary: "本机与离线 CI 均支持 flows check",
            detail: "在任何开发机或内网 CI 运行 rem-graph flows check -p .，无需云端凭据。",
          },
          alternative: {
            status: "no",
            summary: "缺少本地提交前流程门禁",
            detail: "SaaS 代码搜索侧重网页浏览，不提供离线本地的架构链路漂移校验。",
          },
        },
        {
          criterion: "离线与本机优先隐私",
          criterionHint: "金融、政企与严控知识产权的离线环境",
          remgraph: {
            status: "yes",
            summary: "零外传 · 零遥测 · MIT 开源",
            detail:
              "在断网、严控 VPN 或纯内网中照常工作；浏览器查看器仅监听 127.0.0.1 并校验 Host/Origin。",
          },
          alternative: {
            status: "no",
            summary: "需将源码或切片上传至第三方云端",
            detail: "私有仓库必须镜像或分片上传至外部基础设施，带来漫长的安全评估与合规成本。",
          },
        },
        {
          criterion: "编码助手 Token 消耗",
          criterionHint: "每次工具调用的延迟与上下文效率",
          remgraph: {
            status: "yes",
            summary: "本机 stdio/HTTP MCP 9 ms p50 一次返回",
            detail: "无云端限流与按次计费，直接返回精简原文符号与实测调用链。",
          },
          alternative: {
            status: "partial",
            summary: "受限于远端 API 限流与网络抖动",
            detail: "多 Agent 并发调用时易触发速率限制、鉴权过期与远端延迟波动。",
          },
        },
        {
          criterion: "冷启动与内存占用",
          criterionHint: "运维负担与授权模式",
          remgraph: {
            status: "yes",
            summary: "单二进制 · 70–525 MiB 内存 · 免费 MIT",
            detail: "零服务器运维、零按席位续费，单二进制覆盖 38 种语言提取器且内存可控。",
          },
          alternative: {
            status: "no",
            summary: "按席位订阅或重型集群部署",
            detail:
              "云端方案随人数/仓库数线性涨价；企业私有化部署通常需要独立 Kubernetes 集群与专人维护。",
          },
        },
      ],
      footnote:
        "以上 RemGraph 指标均为本机 AS-BUILT 实测：100% 本机、0 LLM、9 ms p50 callers/impact、8.1 s / 3.0 MiB Layer-Lens、70–525 MiB 守护进程内存。",
    },
    splits: [
      {
        eyebrow: "零外传安全边界",
        title: "首日即可通过安全评审——因为没有任何字节离开 localhost。",
        description:
          "金融、医疗、工业与核心闭源研发团队往往因源码外传审批而卡在云端索引工具门口。RemGraph 从根源消除数据出站面：单个 MIT Rust 二进制、本机 SQLite/FTS5 存储、stdio 或 127.0.0.1 MCP，以及可选 32 MB 离线词向量。",
        bullets: [
          "完全断网的内网隔离环境照常运行，绝无许可回连或遥测上报。",
          "通过 rem-graph sync 即刻同步未提交改动，不必把半成品代码推送到远端。",
          "RemGraph 查看器仅绑定 127.0.0.1 并强制校验 Host/Origin 请求头。",
        ],
        pills: ["内网离线可用", "零遥测", "MIT 开源", "仅监听 127.0.0.1"],
        cta: { label: "阅读本机优先隐私说明 →", href: "/docs/privacy" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "local-privacy",
              title: "本机 stdio MCP 与仅回环地址查看器",
              code: PRIVACY_SNIPPET,
            },
          ],
          note: "无需账号、无需云端令牌、零遥测上报、零源码镜像上传。",
        },
      },
    ],
    adoption: {
      eyebrow: "三步接入",
      title: "3 步切换到 100% 离线本机代码图谱",
      description: "无需注册任何云账号：安装一次，为并行工作树挂载 Layer-Lens，并在本机接入 MCP。",
      theme: "dark",
      steps: [
        {
          num: "步骤 01",
          title: "安装带 SHA-256 校验的二进制",
          description: "安装 RemGraph 并在项目内直接构建本机 SQLite/FTS5 代码图谱。",
          codeTitle: "安装与索引",
          code: STEP_1_CMD,
        },
        {
          num: "步骤 02",
          title: "用 Layer-Lens 挂载并行工作树",
          description: "为特性分支创建仅 3.0 MiB 的隔离增量层，零上传、零整库复制。",
          codeTitle: "挂载 Layer-Lens 工作树",
          code: STEP_2_CMD,
        },
        {
          num: "步骤 03",
          title: "写入本机 MCP 配置并检查状态",
          description: "生成项目级 MCP 配置接入编码助手，并随时用 status 核验索引健康。",
          codeTitle: "本机 MCP 接入",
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
          title: "RemGraph 对比 grep/ripgrep 与 LSP",
          desc: "对比多轮文本搜索、多语言 LSP 冷启动与 RemGraph 9 ms p50 单次确定性图查询。",
          cta: "查看对比 →",
          href: "/compare/grep-lsp",
        },
        {
          tag: "方案对比",
          title: "RemGraph 对比纯向量 Code RAG",
          desc: "看确定性 AST 调用边 + Terms Gate 为何全面胜过按块余弦近似检索。",
          cta: "查看对比 →",
          href: "/compare/vector-rag",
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
      title: "关于本机优先 RemGraph 与云端索引的疑问",
      items: [
        {
          question: "RemGraph 会发回遥测数据、校验许可证或静默联网吗？",
          answer:
            "绝不会。RemGraph 采用 MIT 开源协议，在索引、守护进程、CLI 查询与 MCP 服务期间零遥测、零外网请求。",
        },
        {
          question: "多人协作同一仓库时，没有云端服务器怎么共享知识？",
          answer:
            "每位开发者在本机运行轻量索引（70–525 MiB 内存），而团队共识——Terms（.rem-graph/terms.json）与 Business Flows——以纯 JSON 随 Git 提交，所有人与 CI 自动保持一致。",
        },
        {
          question: "新建一个 Git worktree 建索引要多久？",
          answer:
            "借助 Layer-Lens，子工作树复用 main 主索引仅需 8.1 s 与 3.0 MiB（比整库复制小 980 倍），并完全隔离分支间的 callers 与 impact。",
        },
        {
          question: "能否在完全断网的内网 CI 流水线中运行？",
          answer:
            "可以。在临时 CI 容器中设置 REM_GRAPH_NO_DAEMON=1，即可完全离线执行 rem-graph sync、check、terms check 与 flows check 并返回确定性退出码。",
        },
      ],
    },
    cta: {
      eyebrow: "100% 本机 · MIT 开源",
      title: "把私有代码留在 localhost，同时给编码助手 9 ms p50 图谱智能。",
      subtitle: "零云端上传、零按席位收费、零 LLM 调用。",
      primaryCta: { label: "安装 RemGraph", href: "/download" },
      secondaryCta: { label: "了解 Layer-Lens", href: "/layer-lens" },
    },
  },

  vi: {
    slug: "compare/cloud-indexers",
    hero: {
      eyebrow: "REMGRAPH SO VỚI CÔNG CỤ INDEX ĐÁM MÂY",
      title: "Mã nguồn của bạn không bao giờ rời khỏi máy.",
      subtitle:
        "Các dịch vụ index mã trên đám mây buộc phải tải kho mã độc quyền lên máy chủ ngoài, trễ nhịp với chỉnh sửa chưa commit và tính phí theo đầu người. RemGraph chạy 100% trên máy trong một binary Rust MIT duy nhất — truy vấn 9 ms p50, Layer-Lens 8.1 s / 3.0 MiB, 0 LLM và không gửi dữ liệu ra ngoài.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Xem bảng so sánh chi tiết", href: "#comparison-matrix" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "compare-cloud-indexers",
        alt: "Sơ đồ động đối chiếu công cụ index đám mây phải tải mã lên và trễ đồng bộ với daemon SQLite/FTS5 cục bộ 100% air-gapped và Layer-Lens của RemGraph",
        caption:
          "Độ trễ đồng bộ đám mây so với daemon RemGraph cục bộ 100% air-gapped (9 ms p50 · không xuất dữ liệu).",
      },
    },
    stats: [
      { value: "100% Cục bộ", label: "Không tải mã lên · không telemetry" },
      { value: "9 ms p50", label: "Callers & impact tại máy — không RTT mạng" },
      { value: "8.1 s / 3.0 MiB", label: "Lớp delta Layer-Lens tách nhánh tức thì" },
      { value: "MIT · 0 LLM", label: "Không phí theo ghế · không API key" },
    ],
    matrix: {
      eyebrow: "MA TRẬN ĐỐI CHIẾU KỸ THUẬT",
      title: "RemGraph vs Cloud Code Indexers",
      description:
        "So sánh trực diện đồ thị mã chạy hoàn toàn trên máy với nền tảng lập index SaaS đám mây về bảo mật, độ tươi theo nhánh, độ trễ và chi phí.",
      scrollHint: "Vuốt ngang để xem đầy đủ bảng so sánh →",
      criterionColLabel: "Tiêu chí",
      remgraphColLabel: "RemGraph (100% Cục bộ)",
      alternativeColLabel: "Công cụ index đám mây",
      rows: [
        {
          criterion: "Callers & impact nhiều bước",
          criterionHint: "Vùng ảnh hưởng chính xác gồm cả sửa đổi chưa commit",
          remgraph: {
            status: "yes",
            summary: "9 ms p50 trên đồ thị working-tree trực tiếp",
            detail:
              "Đồng bộ tăng dần giúp cạnh gọi/import SQLite/FTS5 khớp ngay với sửa đổi chưa commit trước khi bạn push.",
          },
          alternative: {
            status: "partial",
            summary: "Bản chụp từ xa có độ trễ đồng bộ",
            detail:
              "Index đám mây thường chỉ phản ánh commit đã push hoặc đợt đồng bộ định kỳ, bỏ sót refactor chưa commit và chịu độ trễ mạng.",
          },
        },
        {
          criterion: "Tách nhánh / Git Worktree",
          criterionHint: "Nhiều git worktree cục bộ và nhánh agent song song",
          remgraph: {
            status: "yes",
            summary: "Layer-Lens: 8.1 s / 3.0 MiB mỗi worktree",
            detail:
              "Mỗi git worktree gắn một lớp delta MVCC nhẹ trên index main dùng chung (nhỏ hơn 980× so với nhân bản), tách caller ngay lập tức.",
          },
          alternative: {
            status: "no",
            summary: "Chỉ lập index nhánh đã push lên remote",
            detail:
              "Nhánh tính năng cục bộ và worktree tạm của coding agent vô hình cho tới khi được push và xếp hàng lập index lại.",
          },
        },
        {
          criterion: "Từ vựng nghiệp vụ (Terms Gate)",
          criterionHint: "Từ điển dự án quản lý phiên bản cho mọi agent",
          remgraph: {
            status: "yes",
            summary: "JSON lưu Git nâng tỉ lệ trúng 17% → 96%",
            detail:
              "Thuật ngữ dự án nằm ngay trong .rem-graph/terms.json cạnh mã nguồn — review qua PR và không bị khóa vào nhà cung cấp.",
          },
          alternative: {
            status: "no",
            summary: "Thuật toán xếp hạng SaaS hộp đen",
            detail:
              "Cơ chế xếp hạng nằm sau máy chủ đóng, không có cổng ánh xạ thuật ngữ sang symbol xác định lưu trong Git.",
          },
        },
        {
          criterion: "Kiểm chứng lệch luồng (Flow drift)",
          criterionHint: "Ép buộc chuỗi gọi kiến trúc cả trên máy và CI",
          remgraph: {
            status: "yes",
            summary: "flows check xác định trên laptop & CI nội bộ",
            detail:
              "Chạy rem-graph flows check -p . hoàn toàn ngoại tuyến trên máy dev hoặc CI air-gapped không cần khóa đám mây.",
          },
          alternative: {
            status: "no",
            summary: "Không có cổng kiểm chứng luồng cục bộ",
            detail:
              "Nền tảng tìm kiếm SaaS tập trung duyệt mã trên web hơn là kiểm tra lệch luồng trước khi commit.",
          },
        },
        {
          criterion: "Quyền riêng tư cục bộ / ngoại tuyến",
          criterionHint: "Ngành quản lý nghiêm ngặt, mạng air-gapped",
          remgraph: {
            status: "yes",
            summary: "Không xuất dữ liệu · không telemetry · MIT",
            detail:
              "Chạy mượt trên máy bay, VPN nội bộ hoặc mạng cách ly hoàn toàn. Viewer chỉ lắng nghe 127.0.0.1 kèm kiểm tra Host/Origin.",
          },
          alternative: {
            status: "no",
            summary: "Bắt buộc tải mã nguồn hoặc embedding lên ngoài",
            detail:
              "Kho mã độc quyền phải đồng bộ lên hạ tầng bên thứ ba, kéo dài quá trình thẩm định bảo mật và ký kết DPA.",
          },
        },
        {
          criterion: "Chi phí token cho coding agents",
          criterionHint: "Ngữ cảnh MCP nhanh và xác định mỗi truy vấn",
          remgraph: {
            status: "yes",
            summary: "MCP stdio/HTTP cục bộ 1-shot 9 ms p50",
            detail:
              "Trả symbol nguyên văn và caller đã xác thực ngay tại máy mà không gặp giới hạn tần suất hay tính phí theo lượt gọi.",
          },
          alternative: {
            status: "partial",
            summary: "Gọi API từ xa chịu giới hạn tần suất",
            detail:
              "Gọi tool qua mạng cộng thêm độ trễ RTT, nguy cơ hết hạn token xác thực và giới hạn quota khi chạy nhiều agent.",
          },
        },
        {
          criterion: "Khởi động lạnh & mức RAM",
          criterionHint: "Gánh nặng vận hành & chi phí bản quyền",
          remgraph: {
            status: "yes",
            summary: "Một binary · RAM 70–525 MiB · miễn phí MIT",
            detail:
              "Không máy chủ cần vận hành, không gia hạn theo ghế và giới hạn RAM rõ ràng cho 38 trình trích xuất ngôn ngữ.",
          },
          alternative: {
            status: "no",
            summary: "Thu phí theo ghế SaaS hoặc vận hành cụm server",
            detail:
              "Gói đám mây tăng chi phí theo từng lập trình viên/repo; bản tự cài doanh nghiệp lại đòi hỏi cụm Kubernetes và đội ngũ vận hành.",
          },
        },
      ],
      footnote:
        "Mọi số liệu RemGraph phản ánh thực thi cục bộ AS-BUILT: 100% trên máy, 0 LLM, 9 ms p50 callers/impact, Layer-Lens 8.1 s / 3.0 MiB, RAM daemon 70–525 MiB.",
    },
    splits: [
      {
        eyebrow: "MÔ HÌNH BẢO MẬT ZERO-EGRESS",
        title:
          "Vượt qua thẩm định bảo mật ngay ngày đầu — vì không một byte nào rời khỏi localhost.",
        description:
          "Các đội ngũ tài chính, y tế và sản phẩm mã nguồn đóng thường mất nhiều tháng xin duyệt bảo mật cho dịch vụ index đám mây. RemGraph triệt tiêu hoàn toàn bề mặt rò rỉ dữ liệu: một binary Rust MIT, lưu trữ SQLite/FTS5 cục bộ, MCP qua stdio/127.0.0.1 và mô hình 32 MB ngoại tuyến tùy chọn.",
        bullets: [
          "Hoạt động giống hệt trong mạng cách ly air-gapped, không gọi về máy chủ cấp phép.",
          "Theo dõi ngay chỉnh sửa chưa commit qua rem-graph sync mà không cần push mã dang dở.",
          "RemGraph Viewer chỉ mở trên 127.0.0.1 với cơ chế xác thực Host/Origin chặt chẽ.",
        ],
        pills: ["Sẵn sàng Air-Gapped", "Không Telemetry", "Giấy phép MIT", "Chỉ 127.0.0.1"],
        cta: { label: "Đọc cam kết Quyền riêng tư cục bộ →", href: "/docs/privacy" },
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "local-privacy",
              title: "MCP stdio cục bộ và Viewer chỉ chạy loopback",
              code: PRIVACY_SNIPPET,
            },
          ],
          note: "Không tài khoản, không token đám mây, không telemetry và không sao chép mã nguồn ra ngoài.",
        },
      },
    ],
    adoption: {
      eyebrow: "ÁP DỤNG TRONG 3 BƯỚC",
      title: "Chuyển sang đồ thị mã cục bộ air-gapped trong 3 bước",
      description:
        "Cài một lần, gắn Layer-Lens cho git worktree và nối MCP tại máy mà không cần tạo tài khoản đám mây.",
      theme: "dark",
      steps: [
        {
          num: "BƯỚC 01",
          title: "Cài binary đã kiểm chứng SHA-256",
          description: "Cài RemGraph và dựng index SQLite/FTS5 cục bộ ngay trong kho mã của bạn.",
          codeTitle: "Cài đặt & lập index",
          code: STEP_1_CMD,
        },
        {
          num: "BƯỚC 02",
          title: "Gắn các worktree song song bằng Layer-Lens",
          description:
            "Tạo lớp con tách nhánh 3.0 MiB trên worktree tính năng mà không tải lên hay nhân bản index.",
          codeTitle: "Gắn worktree Layer-Lens",
          code: STEP_2_CMD,
        },
        {
          num: "BƯỚC 03",
          title: "Kết nối MCP cục bộ & kiểm tra trạng thái",
          description:
            "Tạo cấu hình MCP cục bộ cho coding agent và kiểm tra trạng thái index ngay trên máy.",
          codeTitle: "Cấu hình MCP cục bộ",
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
          title: "RemGraph vs grep/ripgrep & LSP",
          desc: "So sánh vòng lặp grep và khởi động LSP nặng nề với truy vấn đồ thị 1-shot 9 ms p50.",
          cta: "Đọc so sánh →",
          href: "/compare/grep-lsp",
        },
        {
          tag: "SO SÁNH",
          title: "RemGraph vs Vector-only Code RAG",
          desc: "Xem vì sao cạnh gọi AST xác thực + Terms Gate vượt trội hơn dự đoán cosine cắt khúc.",
          cta: "Đọc so sánh →",
          href: "/compare/vector-rag",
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
      title: "Thắc mắc về RemGraph cục bộ so với dịch vụ index đám mây",
      items: [
        {
          question:
            "RemGraph có bao giờ gửi telemetry, kiểm tra bản quyền hay gọi mạng ngầm không?",
          answer:
            "Không. RemGraph là mã nguồn mở MIT, hoàn toàn không thu thập telemetry và không thực hiện bất kỳ kết nối mạng nào trong lúc lập index, chạy daemon, truy vấn CLI hay phục vụ MCP.",
        },
        {
          question:
            "Đội ngũ nhiều lập trình viên chia sẻ tri thức thế nào nếu không có máy chủ đám mây?",
          answer:
            "Mỗi lập trình viên chạy index cục bộ nhẹ nhàng (70–525 MiB RAM), còn tri thức dùng chung — Terms (.rem-graph/terms.json) và Business Flows — là tệp JSON commit thẳng vào Git để mọi người và CI tự động đồng bộ.",
        },
        {
          question: "Lập index cho một git worktree mới tốn bao lâu?",
          answer:
            "Với Layer-Lens, gắn một worktree con vào index main có sẵn chỉ mất 8.1 s và 3.0 MiB (nhỏ hơn 980× so với nhân bản toàn bộ index) mà vẫn tách bạch hoàn toàn callers và impact theo nhánh.",
        },
        {
          question: "Có thể chạy RemGraph trong đường ống CI cách ly mạng hoàn toàn không?",
          answer:
            "Có. Đặt REM_GRAPH_NO_DAEMON=1 trong container CI để chạy rem-graph sync, rem-graph check, rem-graph terms check và rem-graph flows check hoàn toàn ngoại tuyến với mã thoát xác định.",
        },
      ],
    },
    cta: {
      eyebrow: "100% TRÊN MÁY · MIT",
      title: "Giữ mã nguồn độc quyền trên localhost — và vẫn trao cho agent đồ thị 9 ms p50.",
      subtitle: "Không tải lên đám mây, không tính phí theo ghế, không gọi LLM.",
      primaryCta: { label: "Cài đặt RemGraph", href: "/download" },
      secondaryCta: { label: "Khám phá Layer-Lens", href: "/layer-lens" },
    },
  },
};
