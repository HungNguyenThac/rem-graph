import type { LocalizedProductPage } from "../product-types";

const ENGINE_CLI_SAMPLE = `rem-graph init .
rem-graph status .
rem-graph callers applyDiscount -p .
rem-graph impact applyDiscount -p . --depth 3`;

export const ENGINE_DATA: LocalizedProductPage = {
  en: {
    slug: "engine",
    hero: {
      eyebrow: "REMGRAPH ENGINE · RUST + TREE-SITTER + SQLITE/FTS5",
      title: "Deterministic local code graph in one Rust binary.",
      subtitle:
        "Parse 38 languages with tree-sitter, store symbols and resolved call edges in bundled SQLite/FTS5, and answer callers, impact, and explore queries in 9 ms p50 — zero LLM calls, zero cloud upload.",
      primaryCta: { label: "Download RemGraph", href: "/download" },
      secondaryCta: { label: "Read Architecture Docs", href: "/docs/dev/architecture" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "engine-overview",
        alt: "RemGraph Engine overview: single Rust binary parsing source with tree-sitter into local SQLite/FTS5 and serving CLI, MCP, and Viewer UI",
        caption:
          "Single native Rust binary serving terminal CLI, MCP agents, and local Viewer UI from one SQLite/FTS5 store.",
      },
    },
    stats: [
      { value: "38", label: "Tree-sitter & template language extractors" },
      { value: "9 ms p50", label: "Measured callers & impact query latency" },
      { value: "70–525 MiB", label: "Shared local daemon RAM footprint" },
      { value: "0 LLM calls", label: "100% deterministic · byte-stable index" },
    ],
    splits: [
      {
        eyebrow: "FOUR-STAGE DETERMINISTIC PIPELINE",
        title: "Parse, resolve, store, and query — byte-stable every run",
        description:
          "Text search cannot separate a call site from a comment or trace three hops through imports. RemGraph extracts AST structure once and resolves cross-file references with recorded confidence levels.",
        bullets: [
          "Parse: 29 Tier-1 full AST grammars plus custom embedded extractors (Vue, Svelte, Astro, Razor, Liquid, MyBatis XML) and 3 Godot resource formats.",
          "Resolve: matches imports, types, and framework edges deterministically; unresolved references stay explicit instead of guessing.",
          "Store: bundled rusqlite (SQLite WAL + FTS5) inside .rem-graph/rem-graph.db — no external database process to install.",
          "Query: CLI and MCP run the exact same graph engine, returning identical verbatim source and call trails.",
        ],
        cta: { label: "Inspect Data Model →", href: "/docs/dev/data-model" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Crate", "Responsibility"],
          rows: [
            [
              { code: "rem-graph-extract" },
              { text: "Source discovery, 38 language/template extractors & unresolved refs" },
            ],
            [
              { code: "rem-graph-store" },
              { text: "Bundled SQLite/FTS5 WAL schema, MVCC layered tables & read leases" },
            ],
            [
              { code: "rem-graph-resolve" },
              { text: "Cross-file import, type, and framework-aware edge resolution" },
            ],
            [
              { code: "rem-graph-graph" },
              { text: "Callers, callees, transitive impact, cycles & scored search" },
            ],
            [
              { code: "rem-graph-daemon" },
              { text: "Shared background watcher, IPC & idle auto-exit (70–525 MiB RAM)" },
            ],
            [
              { code: "rem-graph-mcp" },
              { text: "Native rmcp 3.12 stdio & streamable-HTTP MCP server" },
            ],
          ],
          note: "Extraction stays independent of persistence, and storage stays independent of CLI/MCP presentation.",
        },
      },
      {
        eyebrow: "SHARED DAEMON & INCREMENTAL SYNC",
        title: "One background process for every editor, terminal, and agent",
        description:
          "Every MCP client and CLI session on a repository shares one detached daemon (70–525 MiB RAM) that watches file edits with a 2-second debounce and auto-exits when idle.",
        bullets: [
          "Incremental rem-graph sync re-reads only changed files (size/mtime → sha256) and converges byte-for-byte with a full rebuild.",
          "Respects .gitignore, .rem-graph/config.toml excludes, and skips node_modules, target, dist, and .venv automatically.",
          "Re-reads live files from disk before returning source snippets so agents never see stale line numbers.",
          "Set REM_GRAPH_NO_DAEMON=1 in CI pipelines to run strictly in the foreground.",
        ],
        cta: { label: "Read Daemon & Sync Guide →", href: "/docs/guide/keeping-current" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "engine-daemon",
          alt: "RemGraph shared local daemon architecture serving multiple coding agents and terminals from one SQLite/FTS5 index",
          caption:
            "One shared watcher daemon serves Claude Code, Cursor, Codex, and terminal CLI with automatic idle shutdown.",
        },
      },
      {
        eyebrow: "MULTI-LANGUAGE COVERAGE",
        title: "38 languages & templates out of the box",
        description:
          "From polyglot monorepos to Godot game projects, RemGraph compiles all tree-sitter grammars directly into the single binary — zero language-server plugins or runtime VMs required.",
        pills: [
          "TypeScript / TSX",
          "Rust",
          "Python",
          "Go",
          "Java",
          "C#",
          "C / C++",
          "PHP",
          "Ruby",
          "Swift",
          "Kotlin",
          "Scala",
          "Dart",
          "Vue / Svelte / Astro",
          "GDScript / Godot",
        ],
        cta: { label: "View Full Language Matrix →", href: "/docs/reference/languages" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            { id: "engine-cli", title: "index & query in milliseconds", code: ENGINE_CLI_SAMPLE },
          ],
          note: "Map custom file extensions in .rem-graph/rem-graph.json without restarting the daemon.",
        },
      },
    ],
    faq: {
      eyebrow: "ENGINE FAQ",
      title: "Architecture & runtime questions",
      items: [
        {
          question: "Does RemGraph require running a separate database server?",
          answer:
            "No. SQLite (via rusqlite in WAL mode) and FTS5 are statically compiled into the rem-graph binary. Your project index is a regular file at .rem-graph/rem-graph.db.",
        },
        {
          question: "How much RAM does the shared daemon use?",
          answer:
            "The shared local daemon is tuned for multi-agent developer laptops and typically sits between 70 MiB and 525 MiB depending on repository size, exiting automatically after clients disconnect.",
        },
        {
          question: "Is incremental sync guaranteed to match a full index?",
          answer:
            "Yes. Incremental rem-graph sync updates changed/deleted files and re-resolves affected edges so the resulting database converges byte-for-byte with a clean full rebuild, verified by the project test suite.",
        },
      ],
    },
    cta: {
      eyebrow: "TRY REMGRAPH ENGINE",
      title: "Index your repository locally in one command",
      subtitle:
        "Install the verified Rust binary, run rem-graph init ., and inspect callers and impact in 9 ms p50.",
      primaryCta: { label: "Download RemGraph →", href: "/download" },
      secondaryCta: { label: "Explore Layer-Lens", href: "/layer-lens" },
    },
  },

  zh: {
    slug: "engine",
    hero: {
      eyebrow: "REMGRAPH 引擎 · RUST + TREE-SITTER + SQLITE/FTS5",
      title: "单文件 Rust 本机确定性代码图谱引擎。",
      subtitle:
        "内置 tree-sitter 38 种语言解析器与 SQLite/FTS5 存储，9 ms p50 返回 callers、impact 与 explore 上下文——零 LLM 调用、零云端上传，共享守护进程内存仅 70–525 MiB。",
      primaryCta: { label: "下载安装 RemGraph", href: "/download" },
      secondaryCta: { label: "阅读架构文档 (English)", href: "/docs/dev/architecture" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "engine-overview",
        alt: "RemGraph 引擎全景：单个 Rust 二进制通过 tree-sitter 构建本机 SQLite/FTS5 图谱，同时驱动 CLI、MCP 与浏览器查看器",
        caption:
          "单个原生 Rust 二进制共享一份 SQLite/FTS5 索引，同时为终端 CLI、MCP 助手与查看器供数。",
      },
    },
    stats: [
      { value: "38 种", label: "tree-sitter 语言与模板解析器" },
      { value: "9 ms p50", label: "callers 与 impact 查询实测延迟" },
      { value: "70–525 MiB", label: "本机共享守护进程内存占用" },
      { value: "零 LLM 调用", label: "100% 确定性 · 字节级稳定索引" },
    ],
    splits: [
      {
        eyebrow: "四阶段确定性流水线",
        title: "解析、消解、存储、查询——每次运行字节级一致",
        description:
          "纯文本 grep 分不清函数调用和注释，也无法跨文件追踪多跳影响。RemGraph 一次性解析 AST 结构并按导入和类型规则确定性消解调用边。",
        bullets: [
          "解析：29 种 Tier-1 完整语法树解析器 + 嵌入式模板解析器（Vue、Svelte、Astro、Razor、Liquid、MyBatis XML）与 Godot 资源跟踪。",
          "消解：优先通过导入链与类型信息匹配目标，无法确认的引用保持显式未消解，绝不凭空猜测。",
          "存储：内置 rusqlite（SQLite WAL + FTS5）写入 .rem-graph/rem-graph.db，无需额外安装数据库服务。",
          "查询：CLI 与 MCP 运行完全一致的图引擎，开发者在终端看到的结果与编码助手收到的完全相同。",
        ],
        cta: { label: "查看数据模型 (English) →", href: "/docs/dev/data-model" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Crate 模块", "核心职责"],
          rows: [
            [
              { code: "rem-graph-extract" },
              { text: "源码发现、38 种语言/模板提取与未消解引用收集" },
            ],
            [
              { code: "rem-graph-store" },
              { text: "内置 SQLite/FTS5 WAL 存储、MVCC 分层表与读租约" },
            ],
            [{ code: "rem-graph-resolve" }, { text: "跨文件导入、类型与框架感知调用边消解" }],
            [
              { code: "rem-graph-graph" },
              { text: "callers、callees、传递性 impact、环依赖检测与排序" },
            ],
            [
              { code: "rem-graph-daemon" },
              { text: "共享后台监听进程、IPC 与空闲自动退出（70–525 MiB）" },
            ],
            [
              { code: "rem-graph-mcp" },
              { text: "原生 rmcp 3.12 stdio 与 streamable-HTTP MCP 服务" },
            ],
          ],
          note: "提取层与存储层解耦，存储层与 CLI/MCP 展示层解耦，保障长期可维护性。",
        },
      },
      {
        eyebrow: "共享守护进程与增量同步",
        title: "一个后台进程，服务全部编辑器、终端与编码助手",
        description:
          "同一仓库上的所有 MCP 助手与终端共享一个轻量后台进程（70–525 MiB 内存），保存后 2 秒防抖自动增量更新，无客户端连接时自动退出。",
        bullets: [
          "增量 rem-graph sync 仅重读变动文件（size/mtime → sha256），结果与全量重建字节级一致。",
          "自动遵循 .gitignore 与 .rem-graph/config.toml 排除规则，跳过 node_modules、target、dist 与 .venv。",
          "返回代码片段前即时校验磁盘文件，确保编码助手绝不读到过期行号。",
          "在 CI 流水线中设置 REM_GRAPH_NO_DAEMON=1 即可纯前台运行。",
        ],
        cta: { label: "阅读同步与守护进程指南 →", href: "/docs/guide/keeping-current" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "engine-daemon",
          alt: "RemGraph 共享本机守护进程架构：多个编码助手和终端复用单一 SQLite/FTS5 索引",
          caption:
            "多个编码助手（Claude Code、Cursor、Codex 等）共享一个监听守护进程，空闲自动释放资源。",
        },
      },
      {
        eyebrow: "多语言开箱即用",
        title: "内置 38 种语言与模板解析器",
        description:
          "从多语言大型单体仓库到 Godot 游戏项目，全部 tree-sitter 语法直接编译进单二进制，无需语言服务器插件或外部运行时。",
        pills: [
          "TypeScript / TSX",
          "Rust",
          "Python",
          "Go",
          "Java",
          "C#",
          "C / C++",
          "PHP",
          "Ruby",
          "Swift",
          "Kotlin",
          "Scala",
          "Dart",
          "Vue / Svelte / Astro",
          "GDScript / Godot",
        ],
        cta: { label: "查看支持语言清单 (English) →", href: "/docs/reference/languages" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [{ id: "engine-cli", title: "毫秒级索引与查询", code: ENGINE_CLI_SAMPLE }],
          note: "支持在 .rem-graph/rem-graph.json 中映射自定义文件扩展名，修改后无需重启守护进程。",
        },
      },
    ],
    faq: {
      eyebrow: "引擎常见问题",
      title: "架构与运行机制解答",
      items: [
        {
          question: "需要单独安装或启动数据库服务吗？",
          answer:
            "不需要。SQLite（rusqlite WAL 模式）与 FTS5 已经静态内置在 rem-graph 可执行文件中，索引就是项目目录下的 .rem-graph/rem-graph.db。",
        },
        {
          question: "共享守护进程大概占用多少内存？",
          answer:
            "面向多助手本机开发调优，典型占用在 70–525 MiB 之间（随仓库规模变化），并在最后一个客户端断开后自动退出释放内存。",
        },
        {
          question: "增量 sync 的结果和全量重建完全一致吗？",
          answer:
            "一致。rem-graph sync 仅重解析变动文件并重新消解受影响的边，测试套件按字节级校验增量结果与全量重建等价。",
        },
      ],
    },
    cta: {
      eyebrow: "立即体验",
      title: "一条命令在本地构建确定性代码图谱",
      subtitle:
        "安装带 SHA-256 校验的 Rust 二进制，运行 rem-graph init .，体验 9 ms p50 调用链查询。",
      primaryCta: { label: "前往安装页面 →", href: "/download" },
      secondaryCta: { label: "了解 Layer-Lens 多工作树", href: "/layer-lens" },
    },
  },

  vi: {
    slug: "engine",
    hero: {
      eyebrow: "REMGRAPH ENGINE · RUST + TREE-SITTER + SQLITE/FTS5",
      title: "Đồ thị mã nguồn xác định trong một binary Rust duy nhất.",
      subtitle:
        "Phân tích 38 ngôn ngữ bằng tree-sitter, lưu symbol và cạnh gọi vào SQLite/FTS5 nhúng sẵn, trả lời callers, impact và explore trong 9 ms p50 — không gọi LLM, không tải mã lên đám mây.",
      primaryCta: { label: "Tải xuống RemGraph", href: "/download" },
      secondaryCta: { label: "Đọc tài liệu Kiến trúc (English)", href: "/docs/dev/architecture" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "engine-overview",
        alt: "Tổng quan RemGraph Engine: một binary Rust phân tích mã bằng tree-sitter vào SQLite/FTS5 cục bộ phục vụ CLI, MCP và Viewer UI",
        caption:
          "Một binary Rust duy nhất cấp dữ liệu cho CLI terminal, MCP coding agents và giao diện Viewer từ cùng kho SQLite/FTS5.",
      },
    },
    stats: [
      { value: "38", label: "Trình phân tích ngôn ngữ & template tree-sitter" },
      { value: "9 ms p50", label: "Độ trễ thực đo cho callers & impact" },
      { value: "70–525 MiB", label: "RAM của daemon dùng chung trên máy" },
      { value: "0 lời gọi LLM", label: "100% xác định · ổn định từng byte" },
    ],
    splits: [
      {
        eyebrow: "ĐƯỜNG ỐNG XÁC ĐỊNH 4 GIAI ĐOẠN",
        title: "Phân tích, phân giải, lưu trữ và truy vấn — chuẩn xác mọi lần chạy",
        description:
          "Tìm kiếm văn bản không phân biệt được lời gọi hàm với chú thích, cũng không lần được 3 bậc ảnh hưởng qua import. RemGraph trích xuất cấu trúc AST một lần và lưu kèm mức độ tin cậy của từng cạnh.",
        bullets: [
          "Parse: 29 ngôn ngữ Tier-1 đầy đủ AST cùng trình trích xuất nhúng (Vue, Svelte, Astro, Razor, Liquid, MyBatis XML) và 3 định dạng tài nguyên Godot.",
          "Resolve: ghép nối xuyên tệp theo import, kiểu và framework; tham chiếu không khớp được giữ nguyên trạng thái chưa phân giải thay vì đoán bừa.",
          "Store: rusqlite nhúng sẵn (SQLite WAL + FTS5) trong .rem-graph/rem-graph.db — không phải cài dịch vụ CSDL rời.",
          "Query: CLI và MCP chạy chung đúng một engine đồ thị, trả mã nguồn nguyên văn và chuỗi gọi hàm giống hệt nhau.",
        ],
        cta: { label: "Xem Mô hình dữ liệu (English) →", href: "/docs/dev/data-model" },
        theme: "light",
        visual: {
          kind: "table",
          columns: ["Crate", "Nhiệm vụ"],
          rows: [
            [
              { code: "rem-graph-extract" },
              {
                text: "Quét nguồn, 38 bộ trích xuất ngôn ngữ/template & tham chiếu chưa phân giải",
              },
            ],
            [
              { code: "rem-graph-store" },
              { text: "Schema SQLite/FTS5 WAL nhúng, bảng phân lớp MVCC & lease đọc" },
            ],
            [
              { code: "rem-graph-resolve" },
              { text: "Phân giải import, kiểu dữ liệu và quan hệ framework xuyên tệp" },
            ],
            [
              { code: "rem-graph-graph" },
              { text: "Duyệt callers, callees, impact đa bậc, chu trình import & xếp hạng" },
            ],
            [
              { code: "rem-graph-daemon" },
              { text: "Daemon theo dõi tệp dùng chung, IPC & tự tắt khi rảnh (70–525 MiB)" },
            ],
            [
              { code: "rem-graph-mcp" },
              { text: "Máy chủ MCP rmcp 3.12 chuẩn stdio & streamable-HTTP" },
            ],
          ],
          note: "Tầng trích xuất tách khỏi tầng lưu trữ, và lưu trữ tách khỏi trình bày CLI/MCP.",
        },
      },
      {
        eyebrow: "DAEMON DÙNG CHUNG & ĐỒNG BỘ TĂNG TIẾN",
        title: "Một tiến trình nền cho mọi editor, terminal và coding agent",
        description:
          "Mọi MCP client và phiên terminal trên cùng dự án dùng chung một daemon chạy nền (70–525 MiB RAM), tự debounce 2 giây khi bạn lưu tệp và tự thoát khi không còn kết nối.",
        bullets: [
          "rem-graph sync tăng tiến chỉ đọc lại tệp thay đổi (size/mtime → sha256) và hội tụ chính xác từng byte với bản build lại toàn bộ.",
          "Tự tôn trọng .gitignore, quy tắc loại trừ .rem-graph/config.toml và bỏ qua node_modules, target, dist, .venv.",
          "Luôn đọc lại nội dung trực tiếp từ đĩa trước khi trả mã nguồn để agent không bao giờ nhận dòng mã cũ.",
          "Đặt REM_GRAPH_NO_DAEMON=1 trong CI để chạy hoàn toàn ở foreground.",
        ],
        cta: { label: "Đọc hướng dẫn giữ index luôn mới →", href: "/docs/guide/keeping-current" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "flow",
          diagram: "engine-daemon",
          alt: "Kiến trúc daemon dùng chung của RemGraph phục vụ đồng thời nhiều coding agent và terminal từ một index SQLite/FTS5",
          caption:
            "Một daemon dùng chung phục vụ Claude Code, Cursor, Codex và CLI terminal với cơ chế tự thoát khi nhàn rỗi.",
        },
      },
      {
        eyebrow: "ĐA NGÔN NGỮ TÍCH HỢP SẴN",
        title: "38 ngôn ngữ & template ngay khi cài đặt",
        description:
          "Từ monorepo đa ngôn ngữ tới dự án game Godot, toàn bộ grammar tree-sitter được biên dịch thẳng vào binary — không cần plugin LSP hay máy ảo bên ngoài.",
        pills: [
          "TypeScript / TSX",
          "Rust",
          "Python",
          "Go",
          "Java",
          "C#",
          "C / C++",
          "PHP",
          "Ruby",
          "Swift",
          "Kotlin",
          "Scala",
          "Dart",
          "Vue / Svelte / Astro",
          "GDScript / Godot",
        ],
        cta: { label: "Xem bảng ngôn ngữ hỗ trợ (English) →", href: "/docs/reference/languages" },
        theme: "dark",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "engine-cli",
              title: "lập index & truy vấn trong mili-giây",
              code: ENGINE_CLI_SAMPLE,
            },
          ],
          note: "Ánh xạ phần mở rộng tệp tùy biến trong .rem-graph/rem-graph.json mà không cần khởi động lại daemon.",
        },
      },
    ],
    faq: {
      eyebrow: "CÂU HỎI VỀ ENGINE",
      title: "Giải đáp kiến trúc & vận hành",
      items: [
        {
          question: "RemGraph có cần chạy máy chủ cơ sở dữ liệu riêng không?",
          answer:
            "Không. SQLite (qua rusqlite chế độ WAL) và FTS5 được biên dịch tĩnh ngay bên trong binary rem-graph. Chỉ mục dự án là một tệp .rem-graph/rem-graph.db.",
        },
        {
          question: "Daemon dùng chung tiêu tốn bao nhiêu RAM?",
          answer:
            "Daemon được tối ưu cho máy cá nhân chạy nhiều agent song song, thường dao động 70–525 MiB tùy quy mô kho mã và tự thoát sau khi client ngắt kết nối.",
        },
        {
          question: "Đồng bộ tăng tiến sync có khớp hoàn toàn với dựng lại toàn bộ không?",
          answer:
            "Có. rem-graph sync cập nhật tệp thay đổi/xóa và phân giải lại cạnh liên quan sao cho kết quả khớp từng byte với bản dựng mới hoàn toàn, được kiểm chứng bằng bộ test tự động.",
        },
      ],
    },
    cta: {
      eyebrow: "BẮT ĐẦU VỚI ENGINE",
      title: "Lập index kho mã cục bộ chỉ với một lệnh",
      subtitle:
        "Cài binary Rust kiểm SHA-256, chạy rem-graph init . và truy vấn callers/impact trong 9 ms p50.",
      primaryCta: { label: "Tải xuống RemGraph →", href: "/download" },
      secondaryCta: { label: "Khám phá Layer-Lens", href: "/layer-lens" },
    },
  },
};
