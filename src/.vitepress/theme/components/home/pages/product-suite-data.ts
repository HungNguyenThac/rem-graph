import type { LocalizedProductMap } from "./product-types";

const VIEWER_LAUNCH_CMD = `REM_GRAPH_UI=1 rem-graph ui                # current indexed project (127.0.0.1:4747)
REM_GRAPH_UI=1 rem-graph ui ~/code/my-app  # another indexed project
REM_GRAPH_UI=1 rem-graph ui --no-open      # print URL without opening browser
REM_GRAPH_UI=1 rem-graph ui --read-only    # also refuse saving trails`;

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

const TERMS_TOML_SAMPLE = `# .rem-graph/terms.toml
[terms]
"ansi escape stripping" = ["strip_ansi", "unstyle"]
"terminal color removal" = ["strip_ansi"]
"checkout total" = ["checkout", "applyDiscount", "tax"]`;

const SEARCH_CLI_SAMPLE = `# Verify every declared term still resolves in the index
rem-graph sync . && rem-graph terms check -p .

# Plain-language exploration (Terms Gate + BM25/FTS5 + potion-code-16M-v2 + call graph)
rem-graph explore "how does checkout compute the total" -p .

# Standalone hybrid semantic locator (JSON locations + snippets)
rem-graph semantic "where are ANSI codes stripped" -p . --top-k 5`;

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

export const PRODUCT_SUITE_DATA: LocalizedProductMap<"viewer" | "tools" | "search"> = {
  viewer: {
    en: {
      slug: "viewer",
      hero: {
        eyebrow: "REMGRAPH VIEWER UI · PREVIEW · LOCAL LOOPBACK",
        title: "Read unfamiliar codebases visually from your local index.",
        subtitle:
          "Launch the interactive Svelte reader straight over .rem-graph/ with REM_GRAPH_UI=1 rem-graph ui. Inspect Symbol call trails, Business Flows, dependency-layered Architecture Maps, and Dead Code locally on 127.0.0.1.",
        primaryCta: { label: "Download RemGraph", href: "/download" },
        secondaryCta: { label: "Read Viewer Guide", href: "/docs/guide/viewer" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-home-light.webp",
          darkSrc: "/screens/viewer-home-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer start page showing index composition, saved trails, most depended-on symbols, entry points, and files by language",
          caption: "Start view: index composition, saved trails, high-fan-in symbols, entry points, and language breakdown.",
        },
      },
      stats: [
        { value: "7 views", label: "Start, Symbol, Hierarchy, File, Flow, Map, Dead code" },
        { value: "127.0.0.1", label: "Loopback-only server with Host/Origin checks" },
        { value: "Ctrl+K / ⌘K", label: "Instant symbol, file, or A → B path search" },
        { value: "SVG & PNG", label: "Export architecture maps straight from the UI" },
      ],
      splits: [
        {
          eyebrow: "SYMBOL & TYPE HIERARCHY",
          title: "Callers on the left, verbatim source in the center, callees on the right",
          description:
            "Every call site is marked in the gutter and linked directly to its target. Check 3-hop blast radius (production and test files) and follow type hierarchies for classes, interfaces, and traits without losing your trail.",
          bullets: [
            "Trail bar records every step you clicked and can be saved locally under .rem-graph/ui/trails/.",
            "Dynamic dispatch through traits or interfaces with multiple implementations is flagged explicitly.",
            "Click any file to open the File Outline with incoming/outgoing symbol counts and imports.",
          ],
          cta: { label: "Open Viewer Reference →", href: "/en/docs/reference/ui" },
          theme: "light",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-symbol-light.webp",
            darkSrc: "/screens/viewer-symbol-dark.webp",
            width: 1440,
            height: 900,
            alt: "RemGraph Viewer Symbol view showing callers on the left, annotated source in the middle, and callees on the right",
            caption: "Symbol view: callers, live annotated source, callees, and 3-hop blast radius in one screen.",
          },
        },
        {
          eyebrow: "FLOW & CALL-PATH INSPECTOR",
          title: "Trace how A reaches B — hop by hop with resolution confidence",
          description:
            "Ask \"how does checkout reach tax\" in the command palette and step through every hop opened at the exact call line, backed by a table showing resolution confidence for every edge.",
          bullets: [
            "Each hop card opens straight to the calling line in verbatim source.",
            "Clearly explains when no static call chain exists (callbacks, runtime registration, or reflection).",
            "Matches the exact graph facts served to coding agents over CLI and MCP.",
          ],
          reverse: true,
          theme: "surface",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-flow-light.webp",
            darkSrc: "/screens/viewer-flow-dark.webp",
            width: 1440,
            height: 900,
            alt: "RemGraph Viewer Flow view showing hop-by-hop call path cards opened at each calling line plus edge confidence table",
            caption: "Flow view: step-by-step call path from CLI entry point to the shared engine with edge confidence.",
          },
        },
        {
          eyebrow: "ARCHITECTURE MAP",
          title: "Dependency-layered module maps ready for design reviews",
          description:
            "Groups files into modules and layers them strictly by dependency direction — entry points on top, foundations at the bottom — with edge thickness reflecting call, import, and type weight.",
          bullets: [
            "Pick any subfolder and grouping depth on the right panel to zoom from workspace crates down to packages.",
            "One-click Copy image and Download SVG for PR descriptions, ADRs, and onboarding docs.",
            "Automatically follows light and dark mode with responsive mobile tab navigation below 600 px.",
          ],
          theme: "light",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-map-light.webp",
            darkSrc: "/screens/viewer-map-dark.webp",
            width: 1440,
            height: 900,
            alt: "RemGraph Viewer Architecture Map laying out workspace modules by dependency layer with symbol and file counts",
            caption: "Architecture Map: modules layered above their dependencies with Copy image and Download SVG export.",
          },
        },
        {
          eyebrow: "DEAD CODE AUDIT & SAFE LOOPBACK LAUNCH",
          title: "Spot unreferenced symbols with transparent exclusions",
          description:
            "Dead code lists symbols nothing in the index reaches, largest first, alongside an explicit exclusion panel showing why exported APIs, test files, and component markup hooks were kept out.",
          bullets: [
            "Read-only over your index: never rebuilds or mutates .rem-graph/rem-graph.db.",
            "Binds strictly to 127.0.0.1 (port 4747 or next free port) and rejects foreign Host/Origin headers.",
            "Pass --read-only when sharing screens to disable trail writes too.",
          ],
          reverse: true,
          theme: "dark",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-dead-light.webp",
            darkSrc: "/screens/viewer-dead-dark.webp",
            width: 1440,
            height: 900,
            alt: "RemGraph Viewer Dead Code view listing unreferenced symbols alongside the exclusion breakdown panel",
            caption: "Dead Code view: unreferenced symbols ranked by size with transparent exclusion reasons.",
          },
        },
      ],
      cards: {
        eyebrow: "LAUNCH LOCALLY",
        title: "Preview flag & zero-config loopback startup",
        description: "Index once with rem-graph init ., then open the embedded Svelte viewer whenever you want visual exploration.",
        theme: "surface",
        cols: 2,
        items: [
          {
            tag: "COMMAND",
            title: "REM_GRAPH_UI=1 rem-graph ui",
            desc: "Starts the embedded UI on 127.0.0.1:4747 (or next free port). Add --no-open to print the URL or --read-only to disable saving trails.",
          },
          {
            tag: "SECURITY BOUNDARY",
            title: "Local loopback only",
            desc: "Never listens on 0.0.0.0, validates Host and Origin headers on every request, and opens only indexed files inside your project root.",
          },
        ],
      },
      faq: {
        eyebrow: "VIEWER FAQ",
        title: "Questions about the browser viewer",
        items: [
          {
            question: "Why does the viewer require REM_GRAPH_UI=1?",
            answer:
              "The browser viewer is currently in Preview. Gating it behind REM_GRAPH_UI=1 keeps the default CLI surface focused while letting teams opt in to visual Symbol, Flow, Map, and Dead Code views today.",
          },
          {
            question: "Does the viewer send my code to an external server?",
            answer:
              "Never. The entire Svelte bundle is embedded inside the rem-graph binary and served from 127.0.0.1 directly off your local SQLite index.",
          },
          {
            question: "What does the viewer write to disk?",
            answer:
              "Nothing unless you explicitly save a code-reading trail, which is stored under .rem-graph/ui/trails/. Passing --read-only disables even trail writes.",
          },
        ],
      },
      cta: {
        eyebrow: "EXPLORE VISUALLY",
        title: "Install RemGraph and open your repository map",
        subtitle: "Run rem-graph init . followed by REM_GRAPH_UI=1 rem-graph ui to inspect Symbols, Flows, and Architecture Maps locally.",
        primaryCta: { label: "Download RemGraph →", href: "/download" },
        secondaryCta: { label: "Explore CLI & MCP Tools", href: "/tools" },
      },
    },

    zh: {
      slug: "viewer",
      hero: {
        eyebrow: "REMGRAPH 浏览器查看器 · 预览 · 本机回环",
        title: "直读本机索引，以可视化方式读懂大型代码库。",
        subtitle:
          "运行 REM_GRAPH_UI=1 rem-graph ui 即可在 127.0.0.1 启动内嵌 Svelte 交互式查看器，直观浏览符号调用链、业务路径、分层架构地图与死代码审计。",
        primaryCta: { label: "下载安装 RemGraph", href: "/download" },
        secondaryCta: { label: "阅读查看器指南", href: "/docs/guide/viewer" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-home-light.webp",
          darkSrc: "/screens/viewer-home-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph 查看器起始页：展示索引构成、已保存路径、高频被依赖符号、程序入口与各语言文件分布",
          caption: "起始页：一览索引构成、已保存阅读轨迹、高频核心符号、入口点与语言统计。",
        },
      },
      stats: [
        { value: "7 大视图", label: "起始、符号、类型继承、文件、流程、架构图、死代码" },
        { value: "127.0.0.1", label: "仅监听本机回环并校验 Host/Origin" },
        { value: "Ctrl+K / ⌘K", label: "秒搜符号、文件或 A → B 调用路径" },
        { value: "SVG & PNG", label: "一键复制图片或导出架构矢量图" },
      ],
      splits: [
        {
          eyebrow: "符号与类型继承视图",
          title: "左看调用方、中看原文源码、右看被调用方",
          description:
            "中间栏呈现带调用标记的真实源码，左侧按文件聚合 callers，右侧列出 callees，下方实时统计 3 跳爆炸半径（区分生产代码与测试文件）。",
          bullets: [
            "顶部轨迹栏记录你的阅读跳转路径，可保存至 .rem-graph/ui/trails/ 复盘。",
            "对类、接口或 Trait 自动展示上下游继承树，并标出多实现动态分发点。",
            "点击任意文件即可切换到文件大纲视图，查看入度/出度与导入依赖。",
          ],
          cta: { label: "查看查看器参考 (English) →", href: "/en/docs/reference/ui" },
          theme: "light",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-symbol-light.webp",
            darkSrc: "/screens/viewer-symbol-dark.webp",
            width: 1440,
            height: 900,
            alt: "RemGraph 查看器符号视图：左栏调用方、中栏带调用标记源码、右栏被调用函数",
            caption: "符号视图：同屏查看调用方、源码行号、被调用方与 3 跳影响面。",
          },
        },
        {
          eyebrow: "调用路径与流程视图",
          title: "逐跳追踪 A 如何到达 B，每条边附带消解置信度",
          description:
            "在命令面板直接输入“how does checkout reach tax”，每跳以卡片展开到确切调用行，下方表格列出每一步调用的来源位置与置信度。",
          bullets: [
            "每张跳转卡片精准定位到发起下一跳调用的源码行。",
            "若不存在静态调用链，明确提示可能原因（回调、动态注册或反射）。",
            "与 CLI 和 MCP 返回给编码助手的图谱事实完全一致。",
          ],
          reverse: true,
          theme: "surface",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-flow-light.webp",
            darkSrc: "/screens/viewer-flow-dark.webp",
            width: 1440,
            height: 900,
            alt: "RemGraph 查看器流程视图：展示多跳调用卡片与每跳置信度明细表",
            caption: "流程视图：从 CLI 入口到核心引擎的逐跳源码路径与边置信度。",
          },
        },
        {
          eyebrow: "分层架构地图",
          title: "按依赖层级自动排布模块，评审与入职即开即用",
          description:
            "将目录文件聚合为模块并按依赖关系分层——入口在上、底层基础设施在下，连线粗细直接映射跨模块调用、导入与类型引用数量。",
          bullets: [
            "右侧面板可随时切换目标子目录与分组深度，从 workspace 下钻到具体包。",
            "支持一键 Copy image 与 Download SVG，直接贴入 PR 描述与架构文档。",
            "自动跟随系统明暗主题，600 px 以下自动切换移动端标签栏。",
          ],
          theme: "light",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-map-light.webp",
            darkSrc: "/screens/viewer-map-dark.webp",
            width: 1440,
            height: 900,
            alt: "RemGraph 查看器架构地图：按依赖层级排列各模块并标注符号与文件数量",
            caption: "架构地图：自动按依赖方向分层，支持一键复制图片与导出 SVG。",
          },
        },
        {
          eyebrow: "死代码审计与本机安全边界",
          title: "发现零静态引用符号，同时透明说明排除项",
          description:
            "按代码体量从大到小列出图谱中无入边可达的符号，并在右侧明确列出为何排除导出 API、测试文件及模板组件入口。",
          bullets: [
            "对索引完全只读：不会重建或修改 .rem-graph/rem-graph.db。",
            "仅绑定 127.0.0.1（默认 4747 端口），拒绝非法 Host/Origin 请求。",
            "演示或只读评审时可加 --read-only，连轨迹文件也禁止写入。",
          ],
          reverse: true,
          theme: "dark",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-dead-light.webp",
            darkSrc: "/screens/viewer-dead-dark.webp",
            width: 1440,
            height: 900,
            alt: "RemGraph 查看器死代码视图：列出未引用符号并在右侧解释排除原因",
            caption: "死代码视图：按体量排序无静态引用符号，右侧透明列出排除规则。",
          },
        },
      ],
      cards: {
        eyebrow: "本机启动方式",
        title: "预览开关与零配置回环访问",
        description: "用 rem-graph init . 建好索引后，随时拉起内嵌在二进制中的 Svelte 界面。",
        theme: "surface",
        cols: 2,
        items: [
          {
            tag: "启动命令",
            title: "REM_GRAPH_UI=1 rem-graph ui",
            desc: "默认在 127.0.0.1:4747 启动（端口占用自动顺延）；支持 --no-open 仅打印地址，--read-only 禁止写入轨迹。",
          },
          {
            tag: "安全边界",
            title: "严格本机回环隔离",
            desc: "绝不监听 0.0.0.0，每次请求校验 Host 与 Origin，且仅允许读取项目索引内的受控源码文件。",
          },
        ],
      },
      faq: {
        eyebrow: "查看器常见问题",
        title: "关于预览界面与数据安全",
        items: [
          {
            question: "为什么需要设置 REM_GRAPH_UI=1 才能打开？",
            answer:
              "浏览器查看器目前处于 Preview 阶段。通过环境变量显式开启既保持默认 CLI 简洁，又方便需要可视化代码导航的团队即刻体验。",
          },
          {
            question: "查看器会把代码发送到外部服务器吗？",
            answer:
              "绝不会。整个 Svelte 前端资源已静态嵌入 rem-graph 二进制内部，仅在 127.0.0.1 直读本机 SQLite 索引。",
          },
          {
            question: "打开查看器会修改项目文件吗？",
            answer:
              "不会修改源码或索引；唯一可能写入的是你主动保存的阅读轨迹（位于 .rem-graph/ui/trails/），加上 --read-only 后连轨迹也不会写入。",
          },
        ],
      },
      cta: {
        eyebrow: "可视化探索代码库",
        title: "安装 RemGraph，打开你的项目架构地图",
        subtitle: "执行 rem-graph init . 与 REM_GRAPH_UI=1 rem-graph ui，在本机浏览器直读符号、流程与架构图。",
        primaryCta: { label: "前往安装页面 →", href: "/download" },
        secondaryCta: { label: "了解 CLI 与 MCP 工具", href: "/tools" },
      },
    },

    vi: {
      slug: "viewer",
      hero: {
        eyebrow: "REMGRAPH VIEWER UI · BẢN XEM TRƯỚC · LOOPBACK CỤC BỘ",
        title: "Khám phá codebase lạ trực quan từ index trên máy bạn.",
        subtitle:
          "Mở trình xem Svelte tích hợp thẳng trên .rem-graph/ bằng lệnh REM_GRAPH_UI=1 rem-graph ui. Soi chuỗi gọi Symbol, Business Flow, Bản đồ kiến trúc phân tầng và Dead Code ngay trên 127.0.0.1.",
        primaryCta: { label: "Tải xuống RemGraph", href: "/download" },
        secondaryCta: { label: "Đọc hướng dẫn Viewer", href: "/docs/guide/viewer" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-home-light.webp",
          darkSrc: "/screens/viewer-home-dark.webp",
          width: 1440,
          height: 900,
          alt: "Trang mở đầu RemGraph Viewer hiển thị cấu trúc index, trail đã lưu, symbol phụ thuộc nhiều nhất, điểm vào và thống kê ngôn ngữ",
          caption: "Trang Start: tổng quan cấu trúc đồ thị, trail đã lưu, symbol trung tâm, điểm vào và phân bổ ngôn ngữ.",
        },
      },
      stats: [
        { value: "7 góc nhìn", label: "Start, Symbol, Hierarchy, File, Flow, Map, Dead code" },
        { value: "127.0.0.1", label: "Chỉ lắng nghe loopback kèm kiểm tra Host/Origin" },
        { value: "Ctrl+K / ⌘K", label: "Tìm nhanh symbol, tệp hoặc đường gọi A → B" },
        { value: "SVG & PNG", label: "Sao chép ảnh hoặc tải SVG bản đồ kiến trúc" },
      ],
      splits: [
        {
          eyebrow: "SYMBOL & PHÂN CẤP KIỂU",
          title: "Callers bên trái, mã nguồn nguyên văn ở giữa, callees bên phải",
          description:
            "Mỗi lời gọi hàm được đánh dấu ngay bên lề mã nguồn và liên kết thẳng sang cột phải. Xem nhanh vùng ảnh hưởng 3 bậc (tệp production và test) cùng cây kế thừa class/interface/trait.",
          bullets: [
            "Thanh trail ghi lại hành trình đọc mã và có thể lưu cục bộ tại .rem-graph/ui/trails/.",
            "Cảnh báo rõ các lời gọi đa hình qua trait/interface có nhiều implementation.",
            "Mở ngay File Outline để xem danh sách symbol, số cạnh vào/ra và danh sách import.",
          ],
          cta: { label: "Xem Tham chiếu Viewer (English) →", href: "/en/docs/reference/ui" },
          theme: "light",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-symbol-light.webp",
            darkSrc: "/screens/viewer-symbol-dark.webp",
            width: 1440,
            height: 900,
            alt: "Chế độ xem Symbol trong RemGraph Viewer: callers bên trái, mã nguồn đánh dấu lời gọi ở giữa và callees bên phải",
            caption: "Góc nhìn Symbol: callers, mã nguồn đánh dấu trực tiếp, callees và blast radius 3 bậc trên một màn hình.",
          },
        },
        {
          eyebrow: "FLOW & TRUY VẾT ĐƯỜNG GỌI",
          title: "Trả lời \"A đi tới B bằng cách nào\" — từng bước kèm độ tin cậy",
          description:
            "Gõ \"how does checkout reach tax\" trong thanh tìm nhanh để mở từng thẻ hop tại đúng dòng gọi hàm kế tiếp, kèm bảng liệt kê mức độ tin cậy phân giải cho từng cạnh.",
          bullets: [
            "Mỗi thẻ hop mở thẳng tới đúng dòng mã gọi bước tiếp theo.",
            "Giải thích rõ khi không tồn tại đường gọi tĩnh (callback, đăng ký runtime hoặc reflection).",
            "Đồng nhất 100% với dữ liệu đồ thị mà CLI và MCP cung cấp cho coding agent.",
          ],
          reverse: true,
          theme: "surface",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-flow-light.webp",
            darkSrc: "/screens/viewer-flow-dark.webp",
            width: 1440,
            height: 900,
            alt: "Chế độ xem Flow của RemGraph Viewer hiển thị chuỗi thẻ từng hop kèm bảng độ tin cậy của từng cạnh gọi",
            caption: "Góc nhìn Flow: từng bước từ lệnh CLI tới engine lõi kèm độ tin cậy của mỗi cạnh.",
          },
        },
        {
          eyebrow: "BẢN ĐỒ KIẾN TRÚC",
          title: "Sơ đồ module phân tầng theo chiều phụ thuộc cho buổi review",
          description:
            "Nhóm tệp thành module và sắp tầng theo hướng phụ thuộc — điểm vào ở trên, lớp nền ở dưới — với độ dày đường nối phản ánh tổng số lời gọi, import và tham chiếu kiểu.",
          bullets: [
            "Chọn thư mục con và độ sâu gom nhóm ở bảng phải để phóng to từ crate xuống từng package.",
            "Nút Copy image và Download SVG dùng ngay cho mô tả PR, ADR và tài liệu onboarding.",
            "Tự đổi sáng/tối theo hệ thống và tự chuyển tab gọn gàng trên màn hình dưới 600 px.",
          ],
          theme: "light",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-map-light.webp",
            darkSrc: "/screens/viewer-map-dark.webp",
            width: 1440,
            height: 900,
            alt: "Bản đồ kiến trúc trong RemGraph Viewer sắp tầng các module kèm số lượng symbol và tệp",
            caption: "Architecture Map: các module xếp tầng theo phụ thuộc, hỗ trợ Copy image và Download SVG.",
          },
        },
        {
          eyebrow: "KIỂM TRA DEAD CODE & AN TOÀN LOOPBACK",
          title: "Phát hiện symbol không có tham chiếu kèm danh sách loại trừ minh bạch",
          description:
            "Liệt kê các symbol không có cạnh tĩnh trỏ tới theo thứ tự lớn nhất trước, kèm bảng giải thích rõ những gì được loại trừ (symbol export, tệp test, component markup).",
          bullets: [
            "Chỉ đọc trên index sẵn có: không bao giờ sửa hay dựng lại .rem-graph/rem-graph.db.",
            "Chỉ gắn vào 127.0.0.1 (cổng 4747 hoặc cổng trống kế tiếp), từ chối yêu cầu sai Host/Origin.",
            "Thêm cờ --read-only khi chia sẻ màn hình để khóa cả thao tác lưu trail.",
          ],
          reverse: true,
          theme: "dark",
          visual: {
            kind: "image",
            lightSrc: "/screens/viewer-dead-light.webp",
            darkSrc: "/screens/viewer-dead-dark.webp",
            width: 1440,
            height: 900,
            alt: "Chế độ xem Dead code trong RemGraph Viewer liệt kê các symbol chưa có tham chiếu và bảng lý do loại trừ",
            caption: "Góc nhìn Dead Code: xếp hạng symbol không tham chiếu kèm giải trình loại trừ minh bạch.",
          },
        },
      ],
      cards: {
        eyebrow: "KHỞI CHẠY CỤC BỘ",
        title: "Cờ Preview & bảo vệ ranh giới loopback",
        description: "Chỉ cần chạy rem-graph init . một lần, sau đó bật trình xem Svelte nhúng sẵn bất cứ lúc nào.",
        theme: "surface",
        cols: 2,
        items: [
          {
            tag: "LỆNH MỞ",
            title: "REM_GRAPH_UI=1 rem-graph ui",
            desc: "Khởi chạy giao diện trên 127.0.0.1:4747. Hỗ trợ --no-open để chỉ in địa chỉ và --read-only để tắt ghi trail.",
          },
          {
            tag: "AN TOÀN CỤC BỘ",
            title: "Chỉ chạy trên 127.0.0.1",
            desc: "Không mở cổng ra mạng ngoài, kiểm tra Host/Origin trên mọi request và chỉ mở tệp nằm trong index dự án.",
          },
        ],
      },
      faq: {
        eyebrow: "CÂU HỎI VỀ VIEWER",
        title: "Giải đáp về trình xem trên trình duyệt",
        items: [
          {
            question: "Vì sao mở Viewer cần biến môi trường REM_GRAPH_UI=1?",
            answer:
              "Trình xem đang ở giai đoạn Preview. Yêu cầu REM_GRAPH_UI=1 giữ giao diện CLI mặc định gọn gàng trong khi vẫn cho phép bật ngay các góc nhìn Symbol, Flow, Map và Dead Code.",
          },
          {
            question: "Viewer có gửi mã nguồn ra máy chủ bên ngoài không?",
            answer:
              "Không bao giờ. Toàn bộ ứng dụng Svelte được nhúng trực tiếp trong binary rem-graph và phục vụ cục bộ qua 127.0.0.1 từ tệp SQLite trên máy.",
          },
          {
            question: "Viewer có ghi thêm tệp gì vào kho mã không?",
            answer:
              "Không, trừ khi bạn chủ động bấm lưu một trail đọc mã (lưu trong .rem-graph/ui/trails/). Chạy kèm --read-only sẽ tắt hoàn toàn thao tác ghi này.",
          },
        ],
      },
      cta: {
        eyebrow: "XEM TRỰC QUAN NGAY TRÊN MÁY",
        title: "Cài RemGraph và mở bản đồ kiến trúc dự án",
        subtitle: "Chạy rem-graph init . rồi REM_GRAPH_UI=1 rem-graph ui để xem Symbol, Flow và Architecture Map cục bộ.",
        primaryCta: { label: "Tải xuống RemGraph →", href: "/download" },
        secondaryCta: { label: "Xem CLI & Công cụ MCP", href: "/tools" },
      },
    },
  },

  tools: {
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
          blocks: [{ id: "tools-hero-setup", title: "auto-wire 15+ agents & HTTP MCP", code: TOOLS_QUICK_SETUP }],
          note: "rem-graph install --yes updates only the rem-graph entry and leaves your other MCP servers untouched.",
        },
      },
      stats: [
        { value: "15+ agents", label: "Auto-configured via rem-graph install" },
        { value: "12 MCP tools", label: "6 shown by default · customizable list" },
        { value: "stdio + HTTP", label: "Built on rmcp 3.5.0 · read-only hints" },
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
          cta: { label: "Read Full CLI & MCP Reference →", href: "/en/docs/reference/mcp" },
          theme: "light",
          visual: {
            kind: "table",
            columns: ["Question", "MCP Tool", "CLI Command"],
            rows: [
              [{ text: "How does this area work?" }, { code: "rem_graph_explore" }, { code: "rem-graph explore \"<q>\" -p ." }],
              [{ text: "Show symbol or file source" }, { code: "rem_graph_node" }, { code: "rem-graph node <name> -p ." }],
              [{ text: "Who calls it?" }, { code: "rem_graph_callers" }, { code: "rem-graph callers <name> -p ." }],
              [{ text: "What does changing it reach?" }, { code: "rem_graph_impact" }, { code: "rem-graph impact <name> -p ." }],
              [{ text: "Verify declared business flow" }, { code: "rem_graph_flow" }, { code: "rem-graph flows show <id> -p ." }],
              [{ text: "Locate code by meaning" }, { code: "rem_graph_semantic" }, { code: "rem-graph semantic \"<q>\" -p ." }],
              [{ text: "Detect import cycles" }, { code: "rem_graph_check" }, { code: "rem-graph check -p ." }],
            ],
            note: "All query commands also support -j / --json for machine-readable pipelines.",
          },
        },
        {
          eyebrow: "15+ CODING AGENTS & EDITORS",
          title: "Stdio or streamable HTTP — global or project-local config",
          description:
            "Wire up every supported agent in one command, inspect config snippets with --print-config before writing, or run a detached streamable-HTTP server on 127.0.0.1:8111 for SSH and remote workflows.",
          pills: AGENT_PILLS,
          cta: { label: "Read Agent Setup Guide →", href: "/docs/guide/agents" },
          reverse: true,
          theme: "surface",
          visual: {
            kind: "code",
            blocks: [{ id: "tools-mcp-json", title: "manual stdio mcpServers config", code: TOOLS_MCP_JSON }],
            note: "Pass --target=claude,cursor --local to write project-scoped MCP configs, or add \"-p\", \"/abs/path\" to pin one repo.",
          },
        },
        {
          eyebrow: "BUSINESS FLOWS & CI GATES",
          title: "Catch drifted call chains, circular imports, and affected tests in CI",
          description:
            "Run foreground graph checks in GitHub Actions or local hooks with REM_GRAPH_NO_DAEMON=1: verify declared Business Flows, validate .rem-graph/terms.toml, detect import cycles, and list only tests reachable from changed files.",
          bullets: [
            "rem-graph flows check verifies every declared [entry] → [logic] → [store] call chain against the live tree-sitter graph.",
            "rem-graph terms check fails CI if a mapped symbol is renamed or deleted.",
            "rem-graph affected <files...> --filter 'tests/*' outputs only the tests a change can transitively reach.",
            "rem-graph audit detects orphan Godot resources and dangling scene references.",
          ],
          cta: { label: "Read CLI Reference →", href: "/en/docs/reference/cli" },
          theme: "light",
          visual: {
            kind: "image",
            lightSrc: "/rem-graph-flows-light.webp",
            darkSrc: "/rem-graph-flows-dark.webp",
            width: 2160,
            height: 870,
            alt: "RemGraph Business Flows verification comparing declared call chains against observed live tree-sitter edges",
            caption: "Business Flows verify declared architecture chains against live call-graph evidence on every refactor.",
          },
        },
      ],
      cards: {
        eyebrow: "CI & AUTOMATION SNIPPET",
        title: "Drop-in foreground checks for any pipeline",
        description: "Disable the background daemon in CI with REM_GRAPH_NO_DAEMON=1 and run deterministic graph gates.",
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
              "Built on rmcp 3.5.0, RemGraph negotiates 2024-11-05, 2025-03-26, 2025-06-18, and 2025-11-25 via initialize, plus stateless 2026-07-28 requests over both stdio and streamable HTTP.",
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
        subtitle: "Install RemGraph, index once, and run rem-graph install --yes to wire up Claude Code, Cursor, Codex, OpenCode, and more.",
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
          blocks: [{ id: "tools-hero-setup", title: "一键配置 15+ 助手与 HTTP MCP", code: TOOLS_QUICK_SETUP }],
          note: "rem-graph install --yes 仅写入或更新 rem-graph 条目，不会改动你的其他 MCP 服务配置。",
        },
      },
      stats: [
        { value: "15+ 助手", label: "rem-graph install 一键自动写入配置" },
        { value: "12 个工具", label: "默认暴露 6 个核心工具 · 支持自定义列表" },
        { value: "stdio + HTTP", label: "基于 rmcp 3.5.0 · 全部标记只读提示" },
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
          cta: { label: "查看完整 MCP 参考 (English) →", href: "/en/docs/reference/mcp" },
          theme: "light",
          visual: {
            kind: "table",
            columns: ["常见工程问题", "MCP 工具", "等价 CLI 命令"],
            rows: [
              [{ text: "这块业务逻辑如何运作？" }, { code: "rem_graph_explore" }, { code: "rem-graph explore \"<q>\" -p ." }],
              [{ text: "查看某符号或文件源码" }, { code: "rem_graph_node" }, { code: "rem-graph node <name> -p ." }],
              [{ text: "谁调用了它？" }, { code: "rem_graph_callers" }, { code: "rem-graph callers <name> -p ." }],
              [{ text: "修改它会影响哪些文件？" }, { code: "rem_graph_impact" }, { code: "rem-graph impact <name> -p ." }],
              [{ text: "核验已声明业务流程" }, { code: "rem_graph_flow" }, { code: "rem-graph flows show <id> -p ." }],
              [{ text: "按语义定位代码位置" }, { code: "rem_graph_semantic" }, { code: "rem-graph semantic \"<q>\" -p ." }],
              [{ text: "检查循环导入依赖" }, { code: "rem_graph_check" }, { code: "rem-graph check -p ." }],
            ],
            note: "所有查询命令均支持 -j / --json 输出结构化数据。",
          },
        },
        {
          eyebrow: "15+ 编码助手与编辑器",
          title: "支持 stdio 与 streamable HTTP，全局或项目级配置随选",
          description:
            "一条命令写入已检测到的全部助手配置，也可先用 --print-config 预览，或在远程 SSH 场景启动 127.0.0.1:8111 后台 HTTP MCP 服务。",
          pills: AGENT_PILLS,
          cta: { label: "阅读助手接入文档 →", href: "/docs/guide/agents" },
          reverse: true,
          theme: "surface",
          visual: {
            kind: "code",
            blocks: [{ id: "tools-mcp-json", title: "手动 stdio mcpServers 配置", code: TOOLS_MCP_JSON }],
            note: "加 --target=claude,cursor --local 可写入项目级配置；在 args 中加 \"-p\", \"/abs/path\" 可锁定单仓库。",
          },
        },
        {
          eyebrow: "业务流程与 CI 自动化门禁",
          title: "在 CI 中自动捕获调用链漂移、循环依赖与受影响测试",
          description:
            "设置 REM_GRAPH_NO_DAEMON=1 即可在流水线前台运行确定性图谱门禁：核验业务流程链路、校验术语表符号存在性、检查循环依赖并筛选改动触达的测试文件。",
          bullets: [
            "rem-graph flows check 对照实时 tree-sitter 调用图核验每条 [entry] → [logic] → [store] 业务链路。",
            "rem-graph terms check 在映射符号被重命名或删除时立刻让 CI 失败告警。",
            "rem-graph affected <files...> --filter 'tests/*' 精准列出改动可传递触达的测试集。",
            "rem-graph audit 可审计 Godot 孤立资源与悬空场景引用。",
          ],
          cta: { label: "查看 CLI 参考 (English) →", href: "/en/docs/reference/cli" },
          theme: "light",
          visual: {
            kind: "image",
            lightSrc: "/rem-graph-flows-light.webp",
            darkSrc: "/rem-graph-flows-dark.webp",
            width: 2160,
            height: 870,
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
              "基于 rmcp 3.5.0，支持 initialize 协商 2024-11-05、2025-03-26、2025-06-18、2025-11-25，以及无状态 2026-07-28 协议，同时覆盖 stdio 与 streamable HTTP。",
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
        subtitle: "安装 RemGraph 并运行 rem-graph install --yes，立刻连通 Claude Code、Cursor、Codex、OpenCode 等工具。",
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
          blocks: [{ id: "tools-hero-setup", title: "tự cấu hình 15+ agent & HTTP MCP", code: TOOLS_QUICK_SETUP }],
          note: "rem-graph install --yes chỉ cập nhật mục rem-graph và giữ nguyên toàn bộ MCP server khác của bạn.",
        },
      },
      stats: [
        { value: "15+ agent", label: "Tự cấu hình qua rem-graph install" },
        { value: "12 công cụ MCP", label: "Mặc định hiện 6 công cụ · tùy chỉnh được" },
        { value: "stdio + HTTP", label: "Xây trên rmcp 3.5.0 · gợi ý chỉ đọc" },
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
          cta: { label: "Xem Tham chiếu MCP (English) →", href: "/en/docs/reference/mcp" },
          theme: "light",
          visual: {
            kind: "table",
            columns: ["Câu hỏi kỹ thuật", "Công cụ MCP", "Lệnh CLI tương đương"],
            rows: [
              [{ text: "Khu vực này hoạt động thế nào?" }, { code: "rem_graph_explore" }, { code: "rem-graph explore \"<q>\" -p ." }],
              [{ text: "Xem mã nguồn symbol hoặc tệp" }, { code: "rem_graph_node" }, { code: "rem-graph node <name> -p ." }],
              [{ text: "Ai đang gọi hàm này?" }, { code: "rem_graph_callers" }, { code: "rem-graph callers <name> -p ." }],
              [{ text: "Sửa hàm này ảnh hưởng tới đâu?" }, { code: "rem_graph_impact" }, { code: "rem-graph impact <name> -p ." }],
              [{ text: "Đối chiếu luồng nghiệp vụ" }, { code: "rem_graph_flow" }, { code: "rem-graph flows show <id> -p ." }],
              [{ text: "Tìm mã theo ý nghĩa" }, { code: "rem_graph_semantic" }, { code: "rem-graph semantic \"<q>\" -p ." }],
              [{ text: "Phát hiện vòng lặp import" }, { code: "rem_graph_check" }, { code: "rem-graph check -p ." }],
            ],
            note: "Mọi lệnh truy vấn đều hỗ trợ -j / --json cho tự động hóa.",
          },
        },
        {
          eyebrow: "15+ CODING AGENTS & TRÌNH SOẠN THẢO",
          title: "Stdio hoặc streamable HTTP — cấu hình toàn cục hay theo từng dự án",
          description:
            "Kết nối toàn bộ agent chỉ bằng một lệnh, xem trước cấu hình bằng --print-config hoặc bật máy chủ HTTP chạy nền trên 127.0.0.1:8111 cho phát triển từ xa qua SSH.",
          pills: AGENT_PILLS,
          cta: { label: "Đọc hướng dẫn kết nối Agents →", href: "/docs/guide/agents" },
          reverse: true,
          theme: "surface",
          visual: {
            kind: "code",
            blocks: [{ id: "tools-mcp-json", title: "cấu hình stdio mcpServers thủ công", code: TOOLS_MCP_JSON }],
            note: "Dùng --target=claude,cursor --local để ghi cấu hình cấp dự án, hoặc thêm \"-p\", \"/abs/path\" để cố định một repo.",
          },
        },
        {
          eyebrow: "BUSINESS FLOWS & CỔNG KIỂM TRA CI",
          title: "Bắt lỗi lệch chuỗi gọi hàm, vòng lặp import và lọc test bị ảnh hưởng trong CI",
          description:
            "Đặt REM_GRAPH_NO_DAEMON=1 để chạy kiểm tra đồ thị ở foreground trên CI: đối chiếu Business Flows, kiểm tra .rem-graph/terms.toml, phát hiện chu trình import và chỉ chạy những test bị chạm tới.",
          bullets: [
            "rem-graph flows check đối chiếu từng luồng [entry] → [logic] → [store] khai báo với đồ thị gọi tree-sitter thực tế.",
            "rem-graph terms check báo lỗi CI ngay khi symbol được ánh xạ bị đổi tên hoặc xóa.",
            "rem-graph affected <files...> --filter 'tests/*' xuất đúng danh sách tệp test chịu ảnh hưởng truyền dẫn.",
            "rem-graph audit phát hiện tài nguyên Godot mồ côi và liên kết scene gãy.",
          ],
          cta: { label: "Xem Tham chiếu CLI (English) →", href: "/en/docs/reference/cli" },
          theme: "light",
          visual: {
            kind: "image",
            lightSrc: "/rem-graph-flows-light.webp",
            darkSrc: "/rem-graph-flows-dark.webp",
            width: 2160,
            height: 870,
            alt: "Kiểm chứng Business Flows của RemGraph đối chiếu chuỗi gọi khai báo với các cạnh tree-sitter thực tế",
            caption: "Business Flows liên tục xác minh chuỗi kiến trúc đã khai báo sau mỗi lần refactor.",
          },
        },
      ],
      cards: {
        eyebrow: "MẪU CHẠY CI & AGENT SKILL",
        title: "Chốt kiểm tra foreground gọn nhẹ cho mọi pipeline",
        description: "Tắt daemon trong CI với REM_GRAPH_NO_DAEMON=1 và cài agent skill để đội ngũ và AI dùng chung quy trình.",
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
              "Xây dựng trên rmcp 3.5.0, RemGraph tự thương lượng 2024-11-05, 2025-03-26, 2025-06-18, 2025-11-25 qua initialize, cùng chế độ stateless 2026-07-28 trên cả stdio lẫn streamable HTTP.",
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
        subtitle: "Cài RemGraph, lập index một lần và chạy rem-graph install --yes cho Claude Code, Cursor, Codex, OpenCode.",
        primaryCta: { label: "Tải xuống RemGraph →", href: "/download" },
        secondaryCta: { label: "Khám phá Terms Gate & Tìm kiếm lai", href: "/search" },
      },
    },
  },

  search: {
    en: {
      slug: "search",
      hero: {
        eyebrow: "TERMS GATE + BM25/FTS5 + 32 MB OFFLINE EMBEDDINGS",
        title: "Speak your team's domain words. Land on exact symbols.",
        subtitle:
          "Combine deterministic Terms Gate (17% → 96% declared-phrase explore hit rate) with SQLite BM25/FTS5 lexical scoring and optional 32 MB CPU-only static embeddings (minishlab/potion-code-16M-v2) — zero API keys, zero LLM calls.",
        primaryCta: { label: "Download RemGraph", href: "/download" },
        secondaryCta: { label: "Read Benchmark Evidence", href: "/en/docs/dev/benchmark-comparison" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/rem-graph-terms-light.webp",
          darkSrc: "/rem-graph-terms-dark.webp",
          width: 2160,
          height: 870,
          alt: "RemGraph Terms Gate and hybrid search pipeline mapping domain phrases through terms.toml, FTS5, and offline embeddings to exact symbols",
          caption: "Terms Gate resolves multilingual product vocabulary straight to exact symbol anchors before graph traversal.",
        },
      },
      stats: [
        { value: "17% → 96%", label: "explore hit rate on declared phrases" },
        { value: "4% → 71%", label: "semantic top-5 hit rate with Terms" },
        { value: "32 MB", label: "Offline CPU model (potion-code-16M-v2)" },
        { value: "0 API keys", label: "100% local · opt-out via REM_GRAPH_SEMANTIC=0" },
      ],
      splits: [
        {
          eyebrow: "DETERMINISTIC TERMS GATE",
          title: "Bridge multilingual product language to exact code symbols",
          description:
            "Product tickets talk about \"course stage\" or \"ansi escape stripping\", while source files hold opaque identifiers. Declare one-line mappings in .rem-graph/terms.toml so both developers and coding agents jump straight to the verified symbols.",
          bullets: [
            "Supports multilingual and diacritic-tolerant business phrases with zero LLM inference.",
            "CI-verified with rem-graph terms check -p .: exits non-zero whenever any mapped symbol goes missing or two phrases collide.",
            "Unambiguous term labels also appear automatically when reading a symbol via rem-graph node.",
            "Applies cleanly only when a declared phrase occurs — never distorts unrelated commit or identifier queries.",
          ],
          cta: { label: "Read Terms Reference →", href: "/en/docs/reference/cli" },
          theme: "light",
          visual: {
            kind: "code",
            blocks: [
              { id: "search-terms-toml", title: ".rem-graph/terms.toml", code: TERMS_TOML_SAMPLE },
              { id: "search-terms-cli", title: "verify & explore locally", code: SEARCH_CLI_SAMPLE },
            ],
          },
        },
        {
          eyebrow: "HYBRID BM25/FTS5 + STATIC EMBEDDINGS",
          title: "Measured lift on real monorepo queries — 100% CPU, 100% offline",
          description:
            "RemGraph pairs SQLite FTS5 / BM25 lexical scoring with Semble chunking and the optional 32 MB MIT-licensed minishlab/potion-code-16M-v2 static embedding table. No GPU, no vector database server, and zero network egress.",
          bullets: [
            "Measured across 84 declared phrases (168 queries): explore hit rate rises from 17.3% to 96.4%, and semantic top-5 hit rate rises from 4.2% to 71.4%.",
            "Without the 32 MB model (REM_GRAPH_NO_MODEL=1) or with REM_GRAPH_SEMANTIC=0, search degrades cleanly to BM25/FTS5 + graph traversal.",
            "Graph-expanded answers: rem-graph explore follows callers and callees from matched anchors and returns verbatim disk source plus 3-hop blast radius.",
          ],
          cta: { label: "Inspect Benchmark Methodology →", href: "/en/docs/dev/benchmark-comparison" },
          reverse: true,
          theme: "surface",
          visual: {
            kind: "table",
            columns: ["Query Set (168 / 160 queries)", "With Terms", "Without Terms"],
            rows: [
              [{ text: "Declared phrases: explore hit", strong: true }, { text: "96.4% (0.964)", strong: true }, { text: "17.3% (0.173)" }],
              [{ text: "Declared phrases: semantic top-5 hit", strong: true }, { text: "71.4% (0.714)", strong: true }, { text: "4.2% (0.042)" }],
              [{ text: "Held-out phrases: explore hit" }, { text: "23.7% (0.237)" }, { text: "23.7% (0.237)" }],
              [{ text: "60 commit tasks: anchor name recall" }, { text: "57.7% (0.577)" }, { text: "57.7% (0.577)" }],
            ],
            note: "From docs/benchmark-comparison.md on a 39,451-file reference monorepo. Held-out phrases confirm Terms Gate never degrades non-matching queries.",
          },
        },
        {
          eyebrow: "THREE SIGNALS, ONE DETERMINISTIC ANSWER",
          title: "Why graph expansion beats vector-only code RAG",
          description:
            "Vector-only RAG returns disconnected code chunks and misses callers three hops away. RemGraph uses Terms Gate + hybrid FTS5/static embeddings only to locate entry anchors, then traverses exact tree-sitter edges.",
          bullets: [
            "Exact identifier search (rem-graph search) ranks definitions with multi-signal FTS5 scoring.",
            "Plain-language locator (rem-graph semantic) returns compact JSON locations and snippets via BM25 + potion-code-16M-v2.",
            "Full context exploration (rem-graph explore) combines Terms Gate, hybrid recall, call-graph expansion, and verbatim on-disk files.",
          ],
          cta: { label: "Try Quick Start →", href: "/docs/guide/quick-start" },
          theme: "dark",
          visual: {
            kind: "code",
            blocks: [{ id: "search-ci-check", title: "keep terms & flows current in CI", code: TOOLS_CI_CMD }],
            note: "Every file in potion-code-16M-v2 is SHA-256 verified by the installer and stored locally.",
          },
        },
      ],
      faq: {
        eyebrow: "SEARCH & TERMS FAQ",
        title: "Questions about Terms Gate & embeddings",
        items: [
          {
            question: "Does the graph itself depend on the 32 MB embedding model?",
            answer:
              "No. Tree-sitter extraction, call/import resolution, callers, callees, impact, flows, and exact search never touch the embedding model. The model is strictly an optional locator boost for plain-language explore and semantic queries.",
          },
          {
            question: "What happens if I disable or skip potion-code-16M-v2?",
            answer:
              "Pass REM_GRAPH_NO_MODEL=1 during install or REM_GRAPH_SEMANTIC=0 at runtime. RemGraph runs seamlessly on Terms Gate + BM25/FTS5 + deterministic call-graph traversal.",
          },
          {
            question: "How do teams keep terms.toml from going stale?",
            answer:
              "Run rem-graph terms check -p . in CI. It checks every mapped symbol against the live index and exits non-zero if any symbol is missing or two phrases conflict.",
          },
        ],
      },
      cta: {
        eyebrow: "DETERMINISTIC DISCOVERY",
        title: "Lift explore hit rate from 17% to 96% in your team's words",
        subtitle: "Install RemGraph with the verified 32 MB offline model, add your first terms.toml entries, and verify in CI.",
        primaryCta: { label: "Download RemGraph →", href: "/download" },
        secondaryCta: { label: "Explore CLI & MCP Tools", href: "/tools" },
      },
    },

    zh: {
      slug: "search",
      hero: {
        eyebrow: "TERMS 术语网关 + BM25/FTS5 + 32 MB 离线词向量",
        title: "用团队自己的业务语言，直达精确代码符号。",
        subtitle:
          "融合确定性 Terms Gate（已声明短语 explore 命中率 17% → 96%）、SQLite BM25/FTS5 词法排序与可选 32 MB 纯 CPU 静态模型（minishlab/potion-code-16M-v2）——零 API Key、零 LLM 调用。",
        primaryCta: { label: "下载安装 RemGraph", href: "/download" },
        secondaryCta: { label: "查看实测基准 (English)", href: "/en/docs/dev/benchmark-comparison" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/rem-graph-terms-light.webp",
          darkSrc: "/rem-graph-terms-dark.webp",
          width: 2160,
          height: 870,
          alt: "RemGraph Terms Gate 与混合检索流水线：经由 terms.toml、FTS5 与离线词向量将业务短语映射到精确符号",
          caption: "Terms Gate 在图遍历之前将多语言业务短语直接对齐到真实符号锚点。",
        },
      },
      stats: [
        { value: "17% → 96%", label: "启用 Terms 后已声明短语 explore 命中率" },
        { value: "4% → 71%", label: "启用 Terms 后 semantic Top-5 命中率" },
        { value: "32 MB", label: "离线纯 CPU 模型（potion-code-16M-v2）" },
        { value: "零 API Key", label: "100% 本机运行 · 可随时 REM_GRAPH_SEMANTIC=0" },
      ],
      splits: [
        {
          eyebrow: "确定性术语网关 TERMS GATE",
          title: "将多语言产品术语直接映射到真实代码符号",
          description:
            "需求文档写的是业务词汇，源码里却是技术标识符。在 .rem-graph/terms.toml 中写一行映射，开发者与 AI 编码助手就能零猜测直达对应代码符号。",
          bullets: [
            "支持多语言与拼写/变音容错短语，全程零 LLM 推理。",
            "在 CI 中运行 rem-graph terms check -p .：只要有映射符号失效或短语冲突即返回非零退出码。",
            "用 rem-graph node 查看符号时，无歧义的业务术语标签也会自动展示。",
            "仅在命中已声明短语时生效，绝不干扰其他提交或精确符号查询。",
          ],
          cta: { label: "查看 Terms 命令文档 (English) →", href: "/en/docs/reference/cli" },
          theme: "light",
          visual: {
            kind: "code",
            blocks: [
              { id: "search-terms-toml", title: ".rem-graph/terms.toml", code: TERMS_TOML_SAMPLE },
              { id: "search-terms-cli", title: "本机校验与探索查询", code: SEARCH_CLI_SAMPLE },
            ],
          },
        },
        {
          eyebrow: "混合 BM25/FTS5 + 静态词向量",
          title: "真实大仓查询实测显著提升——纯 CPU、完全离线",
          description:
            "RemGraph 将 SQLite FTS5/BM25 词法排序、Semble 分块与可选 32 MB MIT 协议模型 minishlab/potion-code-16M-v2 结合。无需 GPU、无需独立向量库，零外网数据流出。",
          bullets: [
            "84 条已声明短语（168 次查询）实测：explore 命中率从 17.3% 跃升至 96.4%，semantic Top-5 从 4.2% 升至 71.4%。",
            "跳过 32 MB 模型（REM_GRAPH_NO_MODEL=1）或设 REM_GRAPH_SEMANTIC=0 时，无缝回退到 BM25/FTS5 + 调用图。",
            "基于锚点自动展开调用链：rem-graph explore 返回原文磁盘源码及 3 跳爆炸半径。",
          ],
          cta: { label: "阅读基准评测方法 (English) →", href: "/en/docs/dev/benchmark-comparison" },
          reverse: true,
          theme: "surface",
          visual: {
            kind: "table",
            columns: ["查询集（168 / 160 次）", "启用 Terms", "未启用 Terms"],
            rows: [
              [{ text: "已声明短语：explore 命中率", strong: true }, { text: "96.4% (0.964)", strong: true }, { text: "17.3% (0.173)" }],
              [{ text: "已声明短语：semantic Top-5 命中", strong: true }, { text: "71.4% (0.714)", strong: true }, { text: "4.2% (0.042)" }],
              [{ text: "未声明保留短语：explore 命中" }, { text: "23.7% (0.237)" }, { text: "23.7% (0.237)" }],
              [{ text: "60 个真实提交任务：锚点召回" }, { text: "57.7% (0.577)" }, { text: "57.7% (0.577)" }],
            ],
            note: "数据出自 docs/benchmark-comparison.md（39,451 文件参考仓库）。保留短语行验证 Terms 不会误伤非术语查询。",
          },
        },
        {
          eyebrow: "三信号融合 + 图扩展",
          title: "为什么确定性图扩展优于纯向量代码 RAG",
          description:
            "纯向量 RAG 只返回零散片段，容易遗漏三跳以外的真实调用方。RemGraph 仅用 Terms Gate 与混合检索定位入口锚点，随后沿真实 tree-sitter 调用边精确展开。",
          bullets: [
            "rem-graph search：多信号 FTS5 精确符号名排序。",
            "rem-graph semantic：BM25 + potion-code-16M-v2 输出精简 JSON 位置与代码片段。",
            "rem-graph explore：融合术语网关、混合召回、调用图扩展与最新磁盘源码。",
          ],
          cta: { label: "进入快速上手 →", href: "/docs/guide/quick-start" },
          theme: "dark",
          visual: {
            kind: "code",
            blocks: [{ id: "search-ci-check", title: "在 CI 持续守护术语与流程", code: TOOLS_CI_CMD }],
            note: "potion-code-16M-v2 的每个文件均由安装脚本逐一校验 SHA-256 后落盘。",
          },
        },
      ],
      faq: {
        eyebrow: "检索与术语常见问题",
        title: "关于 Terms Gate 与离线模型",
        items: [
          {
            question: "代码图谱本身依赖 32 MB 向量模型吗？",
            answer:
              "不依赖。tree-sitter 提取、调用边消解、callers、callees、impact、flows 与精确 search 完全不触碰向量模型；该模型仅作为自然语言 explore 与 semantic 的可选增强。",
          },
          {
            question: "如果跳过或关闭 potion-code-16M-v2 会怎样？",
            answer:
              "安装时传 REM_GRAPH_NO_MODEL=1 或运行时设 REM_GRAPH_SEMANTIC=0，RemGraph 会完全通过 Terms Gate + BM25/FTS5 + 确定性调用图正常回答。",
          },
          {
            question: "如何避免 terms.toml 随代码演进过期？",
            answer:
              "在 CI 中加入 rem-graph terms check -p .。它会核验每条映射的目标符号是否仍存在于实时索引中，缺失或冲突时立刻报错。",
          },
        ],
      },
      cta: {
        eyebrow: "确定性语义定位",
        title: "用团队自己的术语，把命中率从 17% 提到 96%",
        subtitle: "安装带校验的 RemGraph 与 32 MB 离线模型，写下首批 terms.toml 并在 CI 中自动守护。",
        primaryCta: { label: "前往安装页面 →", href: "/download" },
        secondaryCta: { label: "了解 CLI 与 MCP 工具", href: "/tools" },
      },
    },

    vi: {
      slug: "search",
      hero: {
        eyebrow: "TERMS GATE + BM25/FTS5 + EMBEDDING NGOẠI TUYẾN 32 MB",
        title: "Hỏi bằng từ vựng của đội ngũ. Trúng ngay đúng symbol.",
        subtitle:
          "Kết hợp Terms Gate xác định (nâng tỉ lệ trúng explore từ 17% → 96%) với xếp hạng từ vựng SQLite BM25/FTS5 và mô hình embedding tĩnh 32 MB thuần CPU tùy chọn (minishlab/potion-code-16M-v2) — không API key, không gọi LLM.",
        primaryCta: { label: "Tải xuống RemGraph", href: "/download" },
        secondaryCta: { label: "Xem số liệu Benchmark (English)", href: "/en/docs/dev/benchmark-comparison" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/rem-graph-terms-light.webp",
          darkSrc: "/rem-graph-terms-dark.webp",
          width: 2160,
          height: 870,
          alt: "Đường ống Terms Gate và tìm kiếm lai của RemGraph ánh xạ cụm từ nghiệp vụ qua terms.toml, FTS5 và embedding ngoại tuyến tới đúng symbol",
          caption: "Terms Gate phân giải cụm từ sản phẩm đa ngôn ngữ thẳng tới neo symbol chính xác trước khi duyệt đồ thị.",
        },
      },
      stats: [
        { value: "17% → 96%", label: "Tỉ lệ trúng explore trên cụm từ khai báo" },
        { value: "4% → 71%", label: "Tỉ lệ trúng top-5 semantic với Terms" },
        { value: "32 MB", label: "Mô hình CPU ngoại tuyến (potion-code-16M-v2)" },
        { value: "0 API key", label: "100% cục bộ · tắt được bằng REM_GRAPH_SEMANTIC=0" },
      ],
      splits: [
        {
          eyebrow: "TERMS GATE XÁC ĐỊNH",
          title: "Nối ngôn ngữ sản phẩm đa ngôn ngữ thẳng tới symbol mã nguồn",
          description:
            "Yêu cầu sản phẩm dùng thuật ngữ nghiệp vụ, còn mã nguồn lại đặt tên kỹ thuật khác hẳn. Khai báo ánh xạ một dòng trong .rem-graph/terms.toml để cả lập trình viên lẫn coding agent nhảy thẳng tới đúng symbol.",
          bullets: [
            "Hỗ trợ cụm từ đa ngôn ngữ, chịu sai dấu, hoàn toàn không gọi LLM.",
            "Kiểm tra tự động trên CI với rem-graph terms check -p .: trả mã lỗi nếu symbol ánh xạ bị xóa hoặc hai cụm từ trùng nhau.",
            "Nhãn thuật ngữ rõ nghĩa cũng tự hiển thị khi đọc symbol bằng rem-graph node.",
            "Chỉ áp dụng khi xuất hiện cụm từ đã khai báo — không làm lệch các truy vấn tên hàm thông thường.",
          ],
          cta: { label: "Xem Tham chiếu Terms (English) →", href: "/en/docs/reference/cli" },
          theme: "light",
          visual: {
            kind: "code",
            blocks: [
              { id: "search-terms-toml", title: ".rem-graph/terms.toml", code: TERMS_TOML_SAMPLE },
              { id: "search-terms-cli", title: "kiểm tra & truy vấn trên máy", code: SEARCH_CLI_SAMPLE },
            ],
          },
        },
        {
          eyebrow: "TÌM KIẾM LAI BM25/FTS5 + EMBEDDING TĨNH",
          title: "Mức tăng độ chính xác đo thực tế trên monorepo — thuần CPU, ngoại tuyến",
          description:
            "RemGraph ghép xếp hạng SQLite FTS5 / BM25 với Semble chunking và bảng embedding tĩnh 32 MB giấy phép MIT minishlab/potion-code-16M-v2. Không cần GPU, không máy chủ vector, không gửi mã ra ngoài.",
          bullets: [
            "Đo trên 84 cụm từ khai báo (168 truy vấn): tỉ lệ trúng explore tăng từ 17.3% lên 96.4%, và top-5 semantic tăng từ 4.2% lên 71.4%.",
            "Khi bỏ qua mô hình 32 MB (REM_GRAPH_NO_MODEL=1) hoặc đặt REM_GRAPH_SEMANTIC=0, truy vấn tự hạ cấp mượt sang BM25/FTS5 + đồ thị.",
            "Mở rộng theo đồ thị: rem-graph explore lần theo callers/callees từ điểm neo để trả mã nguồn thực trên đĩa cùng vùng ảnh hưởng 3 bậc.",
          ],
          cta: { label: "Xem phương pháp đo Benchmark (English) →", href: "/en/docs/dev/benchmark-comparison" },
          reverse: true,
          theme: "surface",
          visual: {
            kind: "table",
            columns: ["Tập truy vấn (168 / 160 lượt)", "Có Terms", "Không Terms"],
            rows: [
              [{ text: "Cụm từ khai báo: trúng explore", strong: true }, { text: "96.4% (0.964)", strong: true }, { text: "17.3% (0.173)" }],
              [{ text: "Cụm từ khai báo: trúng semantic top-5", strong: true }, { text: "71.4% (0.714)", strong: true }, { text: "4.2% (0.042)" }],
              [{ text: "Cụm từ ngoài bảng: trúng explore" }, { text: "23.7% (0.237)" }, { text: "23.7% (0.237)" }],
              [{ text: "60 tác vụ commit: độ phủ neo tên" }, { text: "57.7% (0.577)" }, { text: "57.7% (0.577)" }],
            ],
            note: "Số liệu từ docs/benchmark-comparison.md trên monorepo 39,451 tệp. Hàng cụm từ ngoài bảng xác nhận Terms không làm giảm chất lượng truy vấn khác.",
          },
        },
        {
          eyebrow: "BA TÍN HIỆU, MỘT KẾT QUẢ XÁC ĐỊNH",
          title: "Vì sao mở rộng theo đồ thị vượt trội RAG chỉ dùng vector",
          description:
            "RAG thuần vector chỉ trả các đoạn mã rời rạc và bỏ sót caller cách 3 bậc. RemGraph chỉ dùng Terms Gate + tìm kiếm lai để định vị đúng điểm neo, rồi duyệt cạnh gọi tree-sitter chính xác.",
          bullets: [
            "rem-graph search: tìm tên symbol chính xác với chấm điểm FTS5 đa tín hiệu.",
            "rem-graph semantic: định vị mã theo ý nghĩa bằng BM25 + potion-code-16M-v2 trả JSON gọn.",
            "rem-graph explore: kết hợp Terms Gate, truy hồi lai, mở rộng đồ thị gọi và mã nguồn nguyên văn.",
          ],
          cta: { label: "Mở hướng dẫn Bắt đầu nhanh →", href: "/docs/guide/quick-start" },
          theme: "dark",
          visual: {
            kind: "code",
            blocks: [{ id: "search-ci-check", title: "giữ terms & flows luôn khớp trong CI", code: TOOLS_CI_CMD }],
            note: "Mọi tệp của potion-code-16M-v2 đều được kiểm SHA-256 khi cài đặt và lưu cục bộ.",
          },
        },
      ],
      faq: {
        eyebrow: "CÂU HỎI VỀ TÌM KIẾM & TERMS",
        title: "Giải đáp về Terms Gate và mô hình ngoại tuyến",
        items: [
          {
            question: "Bản thân đồ thị mã có phụ thuộc vào mô hình embedding 32 MB không?",
            answer:
              "Không. Trích xuất tree-sitter, phân giải cạnh gọi/import, callers, callees, impact, flows và search tên chính xác không hề dùng mô hình embedding. Mô hình chỉ tăng cường tùy chọn cho câu hỏi tự nhiên trong explore và semantic.",
          },
          {
            question: "Nếu bỏ qua hoặc tắt potion-code-16M-v2 thì sao?",
            answer:
              "Truyền REM_GRAPH_NO_MODEL=1 lúc cài hoặc REM_GRAPH_SEMANTIC=0 lúc chạy. RemGraph vẫn hoạt động trơn tru bằng Terms Gate + BM25/FTS5 + duyệt đồ thị xác định.",
          },
          {
            question: "Làm sao tránh để terms.toml bị cũ khi refactor?",
            answer:
              "Chạy rem-graph terms check -p . trong CI. Lệnh sẽ đối chiếu mọi symbol đã khai báo với index hiện tại và báo lỗi ngay nếu thiếu hoặc trùng cụm từ.",
          },
        ],
      },
      cta: {
        eyebrow: "ĐỊNH VỊ MÃ XÁC ĐỊNH",
        title: "Nâng tỉ lệ trúng explore từ 17% lên 96% bằng từ vựng dự án",
        subtitle: "Cài RemGraph cùng mô hình ngoại tuyến 32 MB đã kiểm SHA-256, khai báo terms.toml và kiểm chứng ngay trên CI.",
        primaryCta: { label: "Tải xuống RemGraph →", href: "/download" },
        secondaryCta: { label: "Xem CLI & Công cụ MCP", href: "/tools" },
      },
    },
  },
};
