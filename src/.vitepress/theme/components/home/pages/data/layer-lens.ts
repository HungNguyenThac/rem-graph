import type { LocalizedProductPage } from "../product-types";

const LAYER_LENS_CLI_SAMPLE = `# 1. Index the main branch once in the root worktree
rem-graph init ~/src/app

# 2. Attach a parallel worktree as a 3.0 MiB child delta layer
rem-graph init ~/src/app-ticket-1 --parent ~/src/app

# 3. Inspect branch layers & branch-isolated impact
rem-graph layers ~/src/app
rem-graph impact strip_ansi -p ~/src/app-ticket-1 --depth 1

# 4. Clean up layers after branches merge
rem-graph layers prune --merged -p ~/src/app`;

export const LAYER_LENS_DATA: LocalizedProductPage = {
  en: {
    slug: "layer-lens",
    hero: {
      eyebrow: "LAYER-LENS · MULTI-WORKTREE ISOLATION",
      title: "One shared main index. 3.0 MiB per isolated branch.",
      subtitle:
        "Run parallel git worktrees and multi-agent feature branches without duplicating gigabyte indexes. Layer-Lens attaches a 3.0 MiB delta layer in 8.1 s — 980× smaller than re-indexing — while keeping callers and impact strictly branch-isolated.",
      primaryCta: { label: "Download RemGraph", href: "/download" },
      secondaryCta: { label: "Read Benchmark Evidence", href: "/docs/dev/benchmark-comparison" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "layer-lens-overview",
        alt: "Layer-Lens architecture showing one shared SQLite/FTS5 index on main with lightweight branch-isolated delta layers for parallel git worktrees",
        caption:
          "One shared SQLite/FTS5 root store on main + branch-isolated child delta layers for parallel coding agents.",
      },
    },
    stats: [
      { value: "3.0 MiB", label: "Child layer added to shared store" },
      { value: "8.1 s", label: "Child worktree init --parent time" },
      { value: "980× smaller", label: "Compared to 2,949 MiB full index" },
      { value: "10 ms p50", label: "Callers latency on child & root" },
    ],
    splits: [
      {
        eyebrow: "MEASURED ON A 39,451-FILE MONOREPO",
        title: "Stop copying multi-gigabyte indexes for every agent branch",
        description:
          "On a 39,451-file reference monorepo (20,039 indexed source files), indexing main takes 261 s and 2,949 MiB on disk. Attaching a ticket worktree with 20 changed files via init --parent finishes in 8.1 s and adds just 3.0 MiB.",
        bullets: [
          "A layer belongs to a branch; git switch in a child worktree resolves the branch's layer automatically.",
          "Supports chained hierarchies such as main → buffer/<feature> → ticket/<feature>/<id>.",
          "Root symbols remain immediately visible inside every child layer with zero duplicate storage.",
          "Symbols added or refactored in a ticket branch stay strictly invisible to main and sibling branches.",
        ],
        cta: { label: "See Full Benchmark Table →", href: "/docs/dev/benchmark-comparison" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Operation", "Root (main)", "Child (init --parent)"],
          rows: [
            [
              { text: "Index creation time", strong: true },
              { text: "261 s" },
              { text: "8.1 s", strong: true },
            ],
            [
              { text: "Storage added on disk", strong: true },
              { text: "2,949 MiB" },
              { text: "3.0 MiB (980× smaller)", strong: true },
            ],
            [{ text: "Peak RSS", strong: true }, { text: "1.4 GiB" }, { text: "391 MiB" }],
            [{ text: "callers p50 latency", strong: true }, { text: "10 ms" }, { text: "10 ms" }],
            [{ text: "Unchanged sync", strong: true }, { text: "incremental" }, { text: "1.5 s" }],
          ],
          note: "Measured on Apple Silicon (12 cores, 48 GB) on a 39,451-file monorepo with 20 files changed on branch ticket/feat/1.",
        },
      },
      {
        eyebrow: "TRUE BRANCH ISOLATION",
        title: "Different callers per worktree — zero cross-branch contamination",
        description:
          "When Agent A works on main and Agent B refactors a caller in a parallel git worktree, each agent queries its own branch view of the same physical SQLite store.",
        bullets: [
          "Verified on Click 8.1.7: Worktree A reports unstyle:591 as direct caller of strip_ansi while Worktree B cleanly reports plain_terminal_text:603.",
          "Root worktree safety guard: while child layers exist, root sync only commits clean main state so uncommitted scratch edits never corrupt child layers.",
          "Merge & rebase safe: child sync pauses cleanly during git merge/rebase and retries automatically every 30 s until git finishes.",
          "Re-anchor or prune anytime with rem-graph sync --reanchor and rem-graph layers prune --merged.",
        ],
        cta: { label: "Read Layered Storage Model →", href: "/docs/dev/data-model" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "Layer-Lens multi-worktree isolation diagram comparing Worktree A on main and Worktree B on a feature branch",
          caption:
            "Each worktree sees its exact branch state while sharing the base SQLite/FTS5 store on main.",
        },
      },
      {
        eyebrow: "WORKTREE COMMANDS",
        title: "Four commands for multi-agent git worktrees",
        description:
          "Initialize main once, attach each git worktree with --parent, inspect active layers, and prune merged branches without touching the root index.",
        bullets: [
          "rem-graph init <worktree> --parent <root> creates the child delta layer and runs its first sync immediately.",
          "rem-graph layers lists every active branch layer (supports --json for orchestration scripts).",
          "rem-graph uninit in a child worktree removes only that branch's layer — never the shared root.",
        ],
        cta: { label: "Read CLI Reference →", href: "/docs/reference/cli" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "layer-lens-cli",
              title: "multi-worktree lifecycle",
              code: LAYER_LENS_CLI_SAMPLE,
            },
          ],
          note: "All CLI commands, MCP tools, and the shared daemon automatically read the active branch layer for the worktree path.",
        },
      },
    ],
    faq: {
      eyebrow: "LAYER-LENS FAQ",
      title: "Multi-worktree & branch questions",
      items: [
        {
          question: "What happens when main advances while child layers exist?",
          answer:
            "Each child layer keeps reading the parent snapshot it was anchored on until you re-anchor it (rem-graph sync --reanchor) or recreate the layer. A failed sync never corrupts parent or child layers.",
        },
        {
          question: "Can I stack multiple layers like main → feature buffer → ticket?",
          answer:
            "Yes. Passing --parent without an argument automatically anchors ticket/<feature>/<id> on buffer/<feature> if that layer exists in its history, or on main otherwise.",
        },
        {
          question: "What does rem-graph uninit do inside a child worktree?",
          answer:
            "Inside a child worktree, uninit removes only that branch's delta layer and leaves the shared main index and all sibling layers untouched.",
        },
      ],
    },
    cta: {
      eyebrow: "RUN PARALLEL AGENTS WITHOUT INDEX BLOAT",
      title: "Share one index across every git worktree",
      subtitle:
        "Install RemGraph and attach your next feature worktree in 8.1 seconds with just 3.0 MiB of delta storage.",
      primaryCta: { label: "Download RemGraph →", href: "/download" },
      secondaryCta: { label: "Explore RemGraph Engine", href: "/engine" },
    },
  },

  zh: {
    slug: "layer-lens",
    hero: {
      eyebrow: "LAYER-LENS · 多工作树分支隔离",
      title: "一份主干共享索引，每个分支增量仅 3.0 MiB。",
      subtitle:
        "并行开启多个 git worktree 与多编码助手分支时，无需复制 GB 级索引。Layer-Lens 在 8.1 s 内挂载 3.0 MiB 子分支增量层（体积缩小 980×），让每个工作树的 callers 与 impact 严格隔离。",
      primaryCta: { label: "下载安装 RemGraph", href: "/download" },
      secondaryCta: { label: "查看实测基准 (English)", href: "/docs/dev/benchmark-comparison" },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "layer-lens-overview",
        alt: "Layer-Lens 架构图：主分支共享一份 SQLite/FTS5 基础索引，各并行 git worktree 叠加轻量分支隔离增量层",
        caption:
          "主干维护唯一一份 SQLite/FTS5 基础库，并行工作树各自叠加 3.0 MiB 增量层，互不污染。",
      },
    },
    stats: [
      { value: "3.0 MiB", label: "子分支写入共享库的增量体积" },
      { value: "8.1 s", label: "子工作树 init --parent 耗时" },
      { value: "缩小 980×", label: "对比 2,949 MiB 全量主索引" },
      { value: "10 ms p50", label: "主干与子分支 callers 查询延迟" },
    ],
    splits: [
      {
        eyebrow: "39,451 文件大型单体仓库实测",
        title: "告别为每个分支复制 GB 级索引",
        description:
          "在包含 39,451 个文件（20,039 个源码文件）的参考单体仓库中，主分支全量索引耗时 261 s、占盘 2,949 MiB；用 init --parent 挂载含 20 个改动文件的工单分支仅需 8.1 s、新增 3.0 MiB。",
        bullets: [
          "层与 Git 分支绑定：在子工作树执行 git switch 后自动切换到对应分支层。",
          "支持多级串联：如 main → buffer/<feature> → ticket/<feature>/<id>。",
          "子层天然可见主干全部符号，零重复磁盘占用。",
          "工单分支新增或重构的符号严格隔离，绝不泄漏到 main 或其他兄弟分支。",
        ],
        cta: { label: "查看完整基准对比 (English) →", href: "/docs/dev/benchmark-comparison" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["指标", "主干索引 (main)", "子层 (init --parent)"],
          rows: [
            [
              { text: "索引构建耗时", strong: true },
              { text: "261 s" },
              { text: "8.1 s", strong: true },
            ],
            [
              { text: "新增磁盘占用", strong: true },
              { text: "2,949 MiB" },
              { text: "3.0 MiB（缩小 980×）", strong: true },
            ],
            [{ text: "峰值 RSS 内存", strong: true }, { text: "1.4 GiB" }, { text: "391 MiB" }],
            [{ text: "callers p50 延迟", strong: true }, { text: "10 ms" }, { text: "10 ms" }],
            [{ text: "无改动 sync 耗时", strong: true }, { text: "增量扫描" }, { text: "1.5 s" }],
          ],
          note: "测于 Apple Silicon（12 核 48 GB），39,451 文件参考仓库，ticket/feat/1 分支改动 20 个文件。",
        },
      },
      {
        eyebrow: "严格分支隔离",
        title: "不同工作树返回各自调用方，彻底杜绝串支",
        description:
          "当助手 A 在 main 分支排查问题、助手 B 在并行 worktree 重构调用链时，双方基于同一物理 SQLite 文件查询各自独立的分支视图。",
        bullets: [
          "Click 8.1.7 实测验证：工作树 A 返回 strip_ansi 的直接调用方为 unstyle:591，工作树 B 准确返回重构后的 plain_terminal_text:603。",
          "主干保护机制：存在子层时，主干仅在工作区干净且位于主分支时提交同步，防止未提交草稿污染子层。",
          "merge/rebase 安全：子工作树处于合并或变基中时自动暂停写入，每 30 秒重试直至 Git 完成。",
          "随时使用 rem-graph sync --reanchor 重锚，或用 rem-graph layers prune --merged 清理已合并分支层。",
        ],
        cta: { label: "阅读分层数据模型 (English) →", href: "/docs/dev/data-model" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "Layer-Lens 多工作树隔离示意图：对比 main 上的工作树 A 与特性分支上的工作树 B",
          caption:
            "每个 git worktree 看到精确的分支图谱状态，同时共享主干的 SQLite/FTS5 基础索引。",
        },
      },
      {
        eyebrow: "工作树命令行工作流",
        title: "四条命令管理并行多 Agent 工作树",
        description:
          "主分支建一次索引，新工作树用 --parent 秒级接入，合并后一键清理，全程不干扰主干索引。",
        bullets: [
          "rem-graph init <worktree> --parent <root> 创建分支增量层并立即完成首次增量同步。",
          "rem-graph layers 列出全部活跃分支层（支持 --json 供自动化脚本解析）。",
          "在子工作树执行 rem-graph uninit 仅移除当前分支层，绝不删掉共享主索引。",
        ],
        cta: { label: "查看 CLI 参考 (English) →", href: "/docs/reference/cli" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            { id: "layer-lens-cli", title: "多工作树全生命周期", code: LAYER_LENS_CLI_SAMPLE },
          ],
          note: "所有 CLI 命令、MCP 工具与共享守护进程均按工作树路径自动定位当前分支层。",
        },
      },
    ],
    faq: {
      eyebrow: "LAYER-LENS 常见问题",
      title: "多工作树与分支隔离解答",
      items: [
        {
          question: "主干更新后，已有的子分支层会受影响吗？",
          answer:
            "不会破坏现有视图。子层持续读取其锚定时的父层快照，直到你显式运行 rem-graph sync --reanchor 或重新创建；同步失败也不会影响任何已有层。",
        },
        {
          question: "支持 main → buffer → ticket 这样的多层嵌套吗？",
          answer:
            "支持。省略 --parent 参数值时，命名为 ticket/<feature>/<id> 的分支会自动挂接到历史上存在的 buffer/<feature> 层，其余分支默认挂接到 main。",
        },
        {
          question: "在子工作树里执行 rem-graph uninit 会删掉主索引吗？",
          answer:
            "不会。在子工作树执行 uninit 只会删除该分支自身的增量层，主索引与其他工作树完全不受影响。",
        },
      ],
    },
    cta: {
      eyebrow: "多助手并行零冗余",
      title: "为每个 Git 工作树共享同一份主干索引",
      subtitle: "立即安装 RemGraph，8.1 秒、仅 3.0 MiB 即可挂载你的下一个特性分支工作树。",
      primaryCta: { label: "前往安装页面 →", href: "/download" },
      secondaryCta: { label: "了解 RemGraph 引擎", href: "/engine" },
    },
  },

  vi: {
    slug: "layer-lens",
    hero: {
      eyebrow: "LAYER-LENS · TÁCH NHÁNH ĐA WORKTREE",
      title: "Một index main dùng chung. Chỉ 3.0 MiB cho mỗi nhánh tách biệt.",
      subtitle:
        "Chạy song song nhiều git worktree và nhiều coding agent mà không nhân bản hàng gigabyte index. Layer-Lens gắn lớp delta 3.0 MiB trong 8.1 s — nhỏ hơn 980× so với lập lại index — giữ callers và impact tách bạch hoàn toàn theo nhánh.",
      primaryCta: { label: "Tải xuống RemGraph", href: "/download" },
      secondaryCta: {
        label: "Xem số liệu Benchmark (English)",
        href: "/docs/dev/benchmark-comparison",
      },
      theme: "dark",
      visual: {
        kind: "flow",
        diagram: "layer-lens-overview",
        alt: "Kiến trúc Layer-Lens với một index SQLite/FTS5 dùng chung trên main và các lớp delta tách nhánh cho git worktree song song",
        caption:
          "Một kho SQLite/FTS5 gốc trên main kết hợp lớp delta tách nhánh nhẹ cho từng coding agent song song.",
      },
    },
    stats: [
      { value: "3.0 MiB", label: "Dung lượng lớp con thêm vào kho chung" },
      { value: "8.1 s", label: "Thời gian chạy init --parent" },
      { value: "Nhỏ hơn 980×", label: "So với index đầy đủ 2,949 MiB" },
      { value: "10 ms p50", label: "Độ trễ callers trên cả root & nhánh con" },
    ],
    splits: [
      {
        eyebrow: "ĐO THỰC TẾ TRÊN MONOREPO 39,451 TỆP",
        title: "Ngừng nhân bản hàng gigabyte index cho mỗi nhánh agent",
        description:
          "Trên monorepo tham chiếu 39,451 tệp (20,039 tệp mã nguồn), lập index đầy đủ trên main mất 261 s và 2,949 MiB đĩa. Gắn thêm một ticket worktree thay đổi 20 tệp bằng init --parent chỉ tốn 8.1 s và đúng 3.0 MiB.",
        bullets: [
          "Mỗi lớp gắn với một nhánh Git; chạy git switch trong worktree con sẽ tự đổi sang lớp của nhánh tương ứng.",
          "Hỗ trợ chuỗi phân cấp như main → buffer/<feature> → ticket/<feature>/<id>.",
          "Mọi symbol của nhánh gốc đều truy vấn được ngay trong lớp con mà không lưu trùng lặp.",
          "Symbol mới thêm hoặc refactor trên nhánh ticket hoàn toàn vô hình với main và các nhánh song song khác.",
        ],
        cta: {
          label: "Xem bảng benchmark chi tiết (English) →",
          href: "/docs/dev/benchmark-comparison",
        },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Hạng mục", "Root (main)", "Lớp con (init --parent)"],
          rows: [
            [
              { text: "Thời gian tạo index", strong: true },
              { text: "261 s" },
              { text: "8.1 s", strong: true },
            ],
            [
              { text: "Dung lượng đĩa tăng thêm", strong: true },
              { text: "2,949 MiB" },
              { text: "3.0 MiB (nhỏ hơn 980×)", strong: true },
            ],
            [{ text: "Peak RSS", strong: true }, { text: "1.4 GiB" }, { text: "391 MiB" }],
            [{ text: "Độ trễ callers p50", strong: true }, { text: "10 ms" }, { text: "10 ms" }],
            [
              { text: "sync khi chưa đổi tệp", strong: true },
              { text: "tăng tiến" },
              { text: "1.5 s" },
            ],
          ],
          note: "Đo trên Apple Silicon (12 nhân, 48 GB) với monorepo 39,451 tệp và 20 tệp thay đổi trên nhánh ticket/feat/1.",
        },
      },
      {
        eyebrow: "CÔ LẬP NHÁNH TUYỆT ĐỐI",
        title: "Mỗi worktree một tập caller riêng — không lẫn chéo giữa các nhánh",
        description:
          "Khi Agent A đọc main và Agent B refactor hàm gọi ở một git worktree song song, mỗi bên truy vấn đúng trạng thái nhánh của mình trên cùng một tệp SQLite vật lý.",
        bullets: [
          "Đã kiểm chứng trên Click 8.1.7: Worktree A trả caller trực tiếp của strip_ansi là unstyle:591 còn Worktree B trả đúng plain_terminal_text:603.",
          "Chốt bảo vệ nhánh gốc: khi có lớp con, root chỉ sync trạng thái đã commit sạch trên main để thay đổi nháp không làm hỏng lớp con.",
          "An toàn khi merge & rebase: lớp con tự tạm dừng ghi trong lúc git đang merge/rebase và thử lại mỗi 30 giây tới khi xong.",
          "Dễ dàng neo lại hoặc dọn lớp bằng rem-graph sync --reanchor và rem-graph layers prune --merged.",
        ],
        cta: { label: "Xem mô hình lưu trữ phân lớp (English) →", href: "/docs/dev/data-model" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "layer-lens-isolation",
          alt: "Sơ đồ cô lập đa worktree Layer-Lens so sánh Worktree A trên main và Worktree B trên nhánh tính năng",
          caption:
            "Mỗi git worktree nhìn thấy đúng đồ thị của nhánh mình trong khi dùng chung kho SQLite/FTS5 nền trên main.",
        },
      },
      {
        eyebrow: "LỆNH QUẢN LÝ WORKTREE",
        title: "Bốn lệnh cho quy trình đa agent git worktree",
        description:
          "Lập index main một lần, gắn từng worktree bằng --parent, kiểm tra các lớp đang mở và dọn lớp đã merge mà không đụng index gốc.",
        bullets: [
          "rem-graph init <worktree> --parent <root> tạo lớp delta con và chạy đồng bộ ban đầu ngay lập tức.",
          "rem-graph layers liệt kê mọi lớp nhánh đang hoạt động (hỗ trợ --json cho script tự động).",
          "rem-graph uninit trong worktree con chỉ xóa lớp của nhánh đó — không bao giờ xóa kho chung.",
        ],
        cta: { label: "Xem Tham chiếu CLI (English) →", href: "/docs/reference/cli" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            { id: "layer-lens-cli", title: "vòng đời đa worktree", code: LAYER_LENS_CLI_SAMPLE },
          ],
          note: "Mọi lệnh CLI, công cụ MCP và daemon dùng chung tự nhận đúng lớp nhánh theo đường dẫn worktree.",
        },
      },
    ],
    faq: {
      eyebrow: "CÂU HỎI VỀ LAYER-LENS",
      title: "Giải đáp về đa worktree & cô lập nhánh",
      items: [
        {
          question: "Khi main có commit mới thì các lớp con đang chạy có bị ảnh hưởng không?",
          answer:
            "Không. Mỗi lớp con tiếp tục đọc đúng ảnh chụp nhánh cha lúc nó được tạo cho tới khi bạn chạy rem-graph sync --reanchor hoặc tạo lại. Lỗi sync không bao giờ làm hỏng lớp cha hay lớp con.",
        },
        {
          question: "Có xếp chồng nhiều tầng như main → buffer → ticket được không?",
          answer:
            "Có. Khi gọi --parent không kèm tên, nhánh ticket/<feature>/<id> sẽ tự động neo lên lớp buffer/<feature> nếu đã tồn tại trong lịch sử, ngược lại sẽ neo lên main.",
        },
        {
          question: "Chạy rem-graph uninit trong worktree con có xóa mất index main không?",
          answer:
            "Không. Trong worktree con, uninit chỉ gỡ đúng lớp delta của nhánh đó, giữ nguyên index main dùng chung và tất cả worktree khác.",
        },
      ],
    },
    cta: {
      eyebrow: "CHẠY NHIỀU AGENT SONG SONG KHÔNG PHÌNH INDEX",
      title: "Chia sẻ một index duy nhất cho mọi git worktree",
      subtitle:
        "Cài đặt RemGraph và gắn worktree tính năng tiếp theo trong 8.1 giây với chỉ 3.0 MiB delta.",
      primaryCta: { label: "Tải xuống RemGraph →", href: "/download" },
      secondaryCta: { label: "Khám phá RemGraph Engine", href: "/engine" },
    },
  },
};
