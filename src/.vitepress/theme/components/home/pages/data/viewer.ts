import type { LocalizedProductPage } from "../product-types";

const VIEWER_LAUNCH_CMD = `REM_GRAPH_UI=1 rem-graph ui                # current indexed project (127.0.0.1:4747)
REM_GRAPH_UI=1 rem-graph ui ~/code/my-app  # another indexed project
REM_GRAPH_UI=1 rem-graph ui --no-open      # print URL without opening browser
REM_GRAPH_UI=1 rem-graph ui --read-only    # also refuse saving trails`;

export const VIEWER_DATA: LocalizedProductPage = {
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
        caption:
          "Start view: index composition, saved trails, high-fan-in symbols, entry points, and language breakdown.",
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
        cta: { label: "Open Viewer Reference →", href: "/docs/reference/ui" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-symbol-light.webp",
          darkSrc: "/screens/viewer-symbol-dark.webp",
          width: 1440,
          height: 900,
          alt: "RemGraph Viewer Symbol view showing callers on the left, annotated source in the middle, and callees on the right",
          caption:
            "Symbol view: callers, live annotated source, callees, and 3-hop blast radius in one screen.",
        },
      },
      {
        eyebrow: "FLOW & CALL-PATH INSPECTOR",
        title: "Trace how A reaches B — hop by hop with resolution confidence",
        description:
          'Ask "how does checkout reach tax" in the command palette and step through every hop opened at the exact call line, backed by a table showing resolution confidence for every edge.',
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
          caption:
            "Flow view: step-by-step call path from CLI entry point to the shared engine with edge confidence.",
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
          caption:
            "Architecture Map: modules layered above their dependencies with Copy image and Download SVG export.",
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
          caption:
            "Dead Code view: unreferenced symbols ranked by size with transparent exclusion reasons.",
        },
      },
    ],
    cards: {
      eyebrow: "LAUNCH LOCALLY",
      title: "Preview flag & zero-config loopback startup",
      description:
        "Index once with rem-graph init ., then open the embedded Svelte viewer whenever you want visual exploration.",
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
      subtitle:
        "Run rem-graph init . followed by REM_GRAPH_UI=1 rem-graph ui to inspect Symbols, Flows, and Architecture Maps locally.",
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
        cta: { label: "查看查看器参考 (English) →", href: "/docs/reference/ui" },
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
      subtitle:
        "执行 rem-graph init . 与 REM_GRAPH_UI=1 rem-graph ui，在本机浏览器直读符号、流程与架构图。",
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
        caption:
          "Trang Start: tổng quan cấu trúc đồ thị, trail đã lưu, symbol trung tâm, điểm vào và phân bổ ngôn ngữ.",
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
        cta: { label: "Xem Tham chiếu Viewer (English) →", href: "/docs/reference/ui" },
        theme: "light",
        visual: {
          kind: "image",
          lightSrc: "/screens/viewer-symbol-light.webp",
          darkSrc: "/screens/viewer-symbol-dark.webp",
          width: 1440,
          height: 900,
          alt: "Chế độ xem Symbol trong RemGraph Viewer: callers bên trái, mã nguồn đánh dấu lời gọi ở giữa và callees bên phải",
          caption:
            "Góc nhìn Symbol: callers, mã nguồn đánh dấu trực tiếp, callees và blast radius 3 bậc trên một màn hình.",
        },
      },
      {
        eyebrow: "FLOW & TRUY VẾT ĐƯỜNG GỌI",
        title: 'Trả lời "A đi tới B bằng cách nào" — từng bước kèm độ tin cậy',
        description:
          'Gõ "how does checkout reach tax" trong thanh tìm nhanh để mở từng thẻ hop tại đúng dòng gọi hàm kế tiếp, kèm bảng liệt kê mức độ tin cậy phân giải cho từng cạnh.',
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
          caption:
            "Góc nhìn Flow: từng bước từ lệnh CLI tới engine lõi kèm độ tin cậy của mỗi cạnh.",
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
          caption:
            "Architecture Map: các module xếp tầng theo phụ thuộc, hỗ trợ Copy image và Download SVG.",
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
          caption:
            "Góc nhìn Dead Code: xếp hạng symbol không tham chiếu kèm giải trình loại trừ minh bạch.",
        },
      },
    ],
    cards: {
      eyebrow: "KHỞI CHẠY CỤC BỘ",
      title: "Cờ Preview & bảo vệ ranh giới loopback",
      description:
        "Chỉ cần chạy rem-graph init . một lần, sau đó bật trình xem Svelte nhúng sẵn bất cứ lúc nào.",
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
      subtitle:
        "Chạy rem-graph init . rồi REM_GRAPH_UI=1 rem-graph ui để xem Symbol, Flow và Architecture Map cục bộ.",
      primaryCta: { label: "Tải xuống RemGraph →", href: "/download" },
      secondaryCta: { label: "Xem CLI & Công cụ MCP", href: "/tools" },
    },
  },
};
