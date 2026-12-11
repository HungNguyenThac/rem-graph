import type { LocalizedProductMap } from "./product-types";

const ENGINE_CLI_SAMPLE = `rem-graph init .
rem-graph status .
rem-graph callers applyDiscount -p .
rem-graph impact applyDiscount -p . --depth 3`;

const LAYER_LENS_CLI_SAMPLE = `# 1. Index the main branch once in the root worktree
rem-graph init ~/src/app

# 2. Attach a parallel worktree as a 3.0 MiB child delta layer
rem-graph init ~/src/app-ticket-1 --parent ~/src/app

# 3. Inspect branch layers & branch-isolated impact
rem-graph layers ~/src/app
rem-graph impact strip_ansi -p ~/src/app-ticket-1 --depth 1

# 4. Clean up layers after branches merge
rem-graph layers prune --merged -p ~/src/app`;

export const PRODUCT_CORE_DATA: LocalizedProductMap<"engine" | "layer-lens"> = {
  engine: {
    en: {
      slug: "engine",
      hero: {
        eyebrow: "REMGRAPH ENGINE · RUST + TREE-SITTER + SQLITE/FTS5",
        title: "Deterministic local code graph in one Rust binary.",
        subtitle:
          "Parse 38 languages with tree-sitter, store symbols and resolved call edges in bundled SQLite/FTS5, and answer callers, impact, and explore queries in 9 ms p50 — zero LLM calls, zero cloud upload.",
        primaryCta: { label: "Download RemGraph", href: "/download" },
        secondaryCta: { label: "Read Architecture Docs", href: "/en/docs/dev/architecture" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/rem-graph-overview-light.webp",
          darkSrc: "/rem-graph-overview-dark.webp",
          width: 2160,
          height: 1350,
          alt: "RemGraph Engine overview: single Rust binary parsing source with tree-sitter into local SQLite/FTS5 and serving CLI, MCP, and Viewer UI",
          caption: "Single native Rust binary serving terminal CLI, MCP agents, and local Viewer UI from one SQLite/FTS5 store.",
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
          cta: { label: "Inspect Data Model →", href: "/en/docs/dev/data-model" },
          theme: "light",
          visual: {
            kind: "table",
            columns: ["Crate", "Responsibility"],
            rows: [
              [{ code: "rem-graph-extract" }, { text: "Source discovery, 38 language/template extractors & unresolved refs" }],
              [{ code: "rem-graph-store" }, { text: "Bundled SQLite/FTS5 WAL schema, MVCC layered tables & read leases" }],
              [{ code: "rem-graph-resolve" }, { text: "Cross-file import, type, and framework-aware edge resolution" }],
              [{ code: "rem-graph-graph" }, { text: "Callers, callees, transitive impact, cycles & scored search" }],
              [{ code: "rem-graph-daemon" }, { text: "Shared background watcher, IPC & idle auto-exit (70–525 MiB RAM)" }],
              [{ code: "rem-graph-mcp" }, { text: "Native rmcp 3.5.0 stdio & streamable-HTTP MCP server" }],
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
            kind: "image",
            lightSrc: "/rem-graph-daemon-light.webp",
            darkSrc: "/rem-graph-daemon-dark.webp",
            width: 2160,
            height: 922,
            alt: "RemGraph shared local daemon architecture serving multiple coding agents and terminals from one SQLite/FTS5 index",
            caption: "One shared watcher daemon serves Claude Code, Cursor, Codex, and terminal CLI with automatic idle shutdown.",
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
          cta: { label: "View Full Language Matrix →", href: "/en/docs/reference/languages" },
          theme: "dark",
          visual: {
            kind: "code",
            blocks: [{ id: "engine-cli", title: "index & query in milliseconds", code: ENGINE_CLI_SAMPLE }],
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
        subtitle: "Install the verified Rust binary, run rem-graph init ., and inspect callers and impact in 9 ms p50.",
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
        secondaryCta: { label: "阅读架构文档 (English)", href: "/en/docs/dev/architecture" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/rem-graph-overview-light.webp",
          darkSrc: "/rem-graph-overview-dark.webp",
          width: 2160,
          height: 1350,
          alt: "RemGraph 引擎全景：单个 Rust 二进制通过 tree-sitter 构建本机 SQLite/FTS5 图谱，同时驱动 CLI、MCP 与浏览器查看器",
          caption: "单个原生 Rust 二进制共享一份 SQLite/FTS5 索引，同时为终端 CLI、MCP 助手与查看器供数。",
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
          cta: { label: "查看数据模型 (English) →", href: "/en/docs/dev/data-model" },
          theme: "light",
          visual: {
            kind: "table",
            columns: ["Crate 模块", "核心职责"],
            rows: [
              [{ code: "rem-graph-extract" }, { text: "源码发现、38 种语言/模板提取与未消解引用收集" }],
              [{ code: "rem-graph-store" }, { text: "内置 SQLite/FTS5 WAL 存储、MVCC 分层表与读租约" }],
              [{ code: "rem-graph-resolve" }, { text: "跨文件导入、类型与框架感知调用边消解" }],
              [{ code: "rem-graph-graph" }, { text: "callers、callees、传递性 impact、环依赖检测与排序" }],
              [{ code: "rem-graph-daemon" }, { text: "共享后台监听进程、IPC 与空闲自动退出（70–525 MiB）" }],
              [{ code: "rem-graph-mcp" }, { text: "原生 rmcp 3.5.0 stdio 与 streamable-HTTP MCP 服务" }],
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
            kind: "image",
            lightSrc: "/rem-graph-daemon-light.webp",
            darkSrc: "/rem-graph-daemon-dark.webp",
            width: 2160,
            height: 922,
            alt: "RemGraph 共享本机守护进程架构：多个编码助手和终端复用单一 SQLite/FTS5 索引",
            caption: "多个编码助手（Claude Code、Cursor、Codex 等）共享一个监听守护进程，空闲自动释放资源。",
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
          cta: { label: "查看支持语言清单 (English) →", href: "/en/docs/reference/languages" },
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
        subtitle: "安装带 SHA-256 校验的 Rust 二进制，运行 rem-graph init .，体验 9 ms p50 调用链查询。",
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
        secondaryCta: { label: "Đọc tài liệu Kiến trúc (English)", href: "/en/docs/dev/architecture" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/rem-graph-overview-light.webp",
          darkSrc: "/rem-graph-overview-dark.webp",
          width: 2160,
          height: 1350,
          alt: "Tổng quan RemGraph Engine: một binary Rust phân tích mã bằng tree-sitter vào SQLite/FTS5 cục bộ phục vụ CLI, MCP và Viewer UI",
          caption: "Một binary Rust duy nhất cấp dữ liệu cho CLI terminal, MCP coding agents và giao diện Viewer từ cùng kho SQLite/FTS5.",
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
          cta: { label: "Xem Mô hình dữ liệu (English) →", href: "/en/docs/dev/data-model" },
          theme: "light",
          visual: {
            kind: "table",
            columns: ["Crate", "Nhiệm vụ"],
            rows: [
              [{ code: "rem-graph-extract" }, { text: "Quét nguồn, 38 bộ trích xuất ngôn ngữ/template & tham chiếu chưa phân giải" }],
              [{ code: "rem-graph-store" }, { text: "Schema SQLite/FTS5 WAL nhúng, bảng phân lớp MVCC & lease đọc" }],
              [{ code: "rem-graph-resolve" }, { text: "Phân giải import, kiểu dữ liệu và quan hệ framework xuyên tệp" }],
              [{ code: "rem-graph-graph" }, { text: "Duyệt callers, callees, impact đa bậc, chu trình import & xếp hạng" }],
              [{ code: "rem-graph-daemon" }, { text: "Daemon theo dõi tệp dùng chung, IPC & tự tắt khi rảnh (70–525 MiB)" }],
              [{ code: "rem-graph-mcp" }, { text: "Máy chủ MCP rmcp 3.5.0 chuẩn stdio & streamable-HTTP" }],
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
            kind: "image",
            lightSrc: "/rem-graph-daemon-light.webp",
            darkSrc: "/rem-graph-daemon-dark.webp",
            width: 2160,
            height: 922,
            alt: "Kiến trúc daemon dùng chung của RemGraph phục vụ đồng thời nhiều coding agent và terminal từ một index SQLite/FTS5",
            caption: "Một daemon dùng chung phục vụ Claude Code, Cursor, Codex và CLI terminal với cơ chế tự thoát khi nhàn rỗi.",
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
          cta: { label: "Xem bảng ngôn ngữ hỗ trợ (English) →", href: "/en/docs/reference/languages" },
          theme: "dark",
          visual: {
            kind: "code",
            blocks: [{ id: "engine-cli", title: "lập index & truy vấn trong mili-giây", code: ENGINE_CLI_SAMPLE }],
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
        subtitle: "Cài binary Rust kiểm SHA-256, chạy rem-graph init . và truy vấn callers/impact trong 9 ms p50.",
        primaryCta: { label: "Tải xuống RemGraph →", href: "/download" },
        secondaryCta: { label: "Khám phá Layer-Lens", href: "/layer-lens" },
      },
    },
  },

  "layer-lens": {
    en: {
      slug: "layer-lens",
      hero: {
        eyebrow: "LAYER-LENS · MULTI-WORKTREE ISOLATION",
        title: "One shared main index. 3.0 MiB per isolated branch.",
        subtitle:
          "Run parallel git worktrees and multi-agent feature branches without duplicating gigabyte indexes. Layer-Lens attaches a 3.0 MiB delta layer in 8.1 s — 980× smaller than re-indexing — while keeping callers and impact strictly branch-isolated.",
        primaryCta: { label: "Download RemGraph", href: "/download" },
        secondaryCta: { label: "Read Benchmark Evidence", href: "/en/docs/dev/benchmark-comparison" },
        theme: "dark",
        visual: {
          kind: "image",
          lightSrc: "/rem-graph-layer-lens-light.webp",
          darkSrc: "/rem-graph-layer-lens-dark.webp",
          width: 2160,
          height: 1200,
          alt: "Layer-Lens architecture showing one shared SQLite/FTS5 index on main with lightweight branch-isolated delta layers for parallel git worktrees",
          caption: "One shared SQLite/FTS5 root store on main + branch-isolated child delta layers for parallel coding agents.",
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
          cta: { label: "See Full Benchmark Table →", href: "/en/docs/dev/benchmark-comparison" },
          theme: "light",
          visual: {
            kind: "table",
            columns: ["Operation", "Root (main)", "Child (init --parent)"],
            rows: [
              [{ text: "Index creation time", strong: true }, { text: "261 s" }, { text: "8.1 s", strong: true }],
              [{ text: "Storage added on disk", strong: true }, { text: "2,949 MiB" }, { text: "3.0 MiB (980× smaller)", strong: true }],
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
          cta: { label: "Read Layered Storage Model →", href: "/en/docs/dev/data-model" },
          reverse: true,
          theme: "surface",
          visual: {
            kind: "image",
            lightSrc: "/rem-graph-layer-lens-light.webp",
            darkSrc: "/rem-graph-layer-lens-dark.webp",
            width: 2160,
            height: 1200,
            alt: "Layer-Lens multi-worktree isolation diagram comparing Worktree A on main and Worktree B on a feature branch",
            caption: "Each worktree sees its exact branch state while sharing the base SQLite/FTS5 store on main.",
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
          cta: { label: "Read CLI Reference →", href: "/en/docs/reference/cli" },
          theme: "dark",
          visual: {
            kind: "code",
            blocks: [{ id: "layer-lens-cli", title: "multi-worktree lifecycle", code: LAYER_LENS_CLI_SAMPLE }],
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
        subtitle: "Install RemGraph and attach your next feature worktree in 8.1 seconds with just 3.0 MiB of delta storage.",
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
        secondaryCta: { label: "查看实测基准 (English)", href: "/en/docs/dev/benchmark-comparison" },
        theme: "dark",
        visual: {
          kind: "image",
          lightSrc: "/rem-graph-layer-lens-light.webp",
          darkSrc: "/rem-graph-layer-lens-dark.webp",
          width: 2160,
          height: 1200,
          alt: "Layer-Lens 架构图：主分支共享一份 SQLite/FTS5 基础索引，各并行 git worktree 叠加轻量分支隔离增量层",
          caption: "主干维护唯一一份 SQLite/FTS5 基础库，并行工作树各自叠加 3.0 MiB 增量层，互不污染。",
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
          cta: { label: "查看完整基准对比 (English) →", href: "/en/docs/dev/benchmark-comparison" },
          theme: "light",
          visual: {
            kind: "table",
            columns: ["指标", "主干索引 (main)", "子层 (init --parent)"],
            rows: [
              [{ text: "索引构建耗时", strong: true }, { text: "261 s" }, { text: "8.1 s", strong: true }],
              [{ text: "新增磁盘占用", strong: true }, { text: "2,949 MiB" }, { text: "3.0 MiB（缩小 980×）", strong: true }],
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
          cta: { label: "阅读分层数据模型 (English) →", href: "/en/docs/dev/data-model" },
          reverse: true,
          theme: "surface",
          visual: {
            kind: "image",
            lightSrc: "/rem-graph-layer-lens-light.webp",
            darkSrc: "/rem-graph-layer-lens-dark.webp",
            width: 2160,
            height: 1200,
            alt: "Layer-Lens 多工作树隔离示意图：对比 main 上的工作树 A 与特性分支上的工作树 B",
            caption: "每个 git worktree 看到精确的分支图谱状态，同时共享主干的 SQLite/FTS5 基础索引。",
          },
        },
        {
          eyebrow: "工作树命令行工作流",
          title: "四条命令管理并行多 Agent 工作树",
          description: "主分支建一次索引，新工作树用 --parent 秒级接入，合并后一键清理，全程不干扰主干索引。",
          bullets: [
            "rem-graph init <worktree> --parent <root> 创建分支增量层并立即完成首次增量同步。",
            "rem-graph layers 列出全部活跃分支层（支持 --json 供自动化脚本解析）。",
            "在子工作树执行 rem-graph uninit 仅移除当前分支层，绝不删掉共享主索引。",
          ],
          cta: { label: "查看 CLI 参考 (English) →", href: "/en/docs/reference/cli" },
          theme: "dark",
          visual: {
            kind: "code",
            blocks: [{ id: "layer-lens-cli", title: "多工作树全生命周期", code: LAYER_LENS_CLI_SAMPLE }],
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
        secondaryCta: { label: "Xem số liệu Benchmark (English)", href: "/en/docs/dev/benchmark-comparison" },
        theme: "dark",
        visual: {
          kind: "image",
          lightSrc: "/rem-graph-layer-lens-light.webp",
          darkSrc: "/rem-graph-layer-lens-dark.webp",
          width: 2160,
          height: 1200,
          alt: "Kiến trúc Layer-Lens với một index SQLite/FTS5 dùng chung trên main và các lớp delta tách nhánh cho git worktree song song",
          caption: "Một kho SQLite/FTS5 gốc trên main kết hợp lớp delta tách nhánh nhẹ cho từng coding agent song song.",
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
          cta: { label: "Xem bảng benchmark chi tiết (English) →", href: "/en/docs/dev/benchmark-comparison" },
          theme: "light",
          visual: {
            kind: "table",
            columns: ["Hạng mục", "Root (main)", "Lớp con (init --parent)"],
            rows: [
              [{ text: "Thời gian tạo index", strong: true }, { text: "261 s" }, { text: "8.1 s", strong: true }],
              [{ text: "Dung lượng đĩa tăng thêm", strong: true }, { text: "2,949 MiB" }, { text: "3.0 MiB (nhỏ hơn 980×)", strong: true }],
              [{ text: "Peak RSS", strong: true }, { text: "1.4 GiB" }, { text: "391 MiB" }],
              [{ text: "Độ trễ callers p50", strong: true }, { text: "10 ms" }, { text: "10 ms" }],
              [{ text: "sync khi chưa đổi tệp", strong: true }, { text: "tăng tiến" }, { text: "1.5 s" }],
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
          cta: { label: "Xem mô hình lưu trữ phân lớp (English) →", href: "/en/docs/dev/data-model" },
          reverse: true,
          theme: "surface",
          visual: {
            kind: "image",
            lightSrc: "/rem-graph-layer-lens-light.webp",
            darkSrc: "/rem-graph-layer-lens-dark.webp",
            width: 2160,
            height: 1200,
            alt: "Sơ đồ cô lập đa worktree Layer-Lens so sánh Worktree A trên main và Worktree B trên nhánh tính năng",
            caption: "Mỗi git worktree nhìn thấy đúng đồ thị của nhánh mình trong khi dùng chung kho SQLite/FTS5 nền trên main.",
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
          cta: { label: "Xem Tham chiếu CLI (English) →", href: "/en/docs/reference/cli" },
          theme: "dark",
          visual: {
            kind: "code",
            blocks: [{ id: "layer-lens-cli", title: "vòng đời đa worktree", code: LAYER_LENS_CLI_SAMPLE }],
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
        subtitle: "Cài đặt RemGraph và gắn worktree tính năng tiếp theo trong 8.1 giây với chỉ 3.0 MiB delta.",
        primaryCta: { label: "Tải xuống RemGraph →", href: "/download" },
        secondaryCta: { label: "Khám phá RemGraph Engine", href: "/engine" },
      },
    },
  },
};
