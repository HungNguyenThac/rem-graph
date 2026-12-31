import type { LocalizedProductPage } from "../product-types";

const TERMS_JSON_SAMPLE = `{
  "terms": {
    "ansi escape stripping": ["strip_ansi", "unstyle"],
    "terminal color removal": ["strip_ansi"],
    "checkout total": ["checkout", "applyDiscount", "tax"]
  }
}`;

const SEARCH_CLI_SAMPLE = `# Verify every declared term still resolves in the index
rem-graph sync . && rem-graph terms check -p .

# Plain-language exploration (Terms Gate + BM25/FTS5 + potion-code-16M-v2 + call graph)
rem-graph explore "how does checkout compute the total" -p .

# Standalone hybrid semantic locator (JSON locations + snippets)
rem-graph semantic "where are ANSI codes stripped" -p . --top-k 5`;

const TOOLS_CI_CMD = `export REM_GRAPH_NO_DAEMON=1
rem-graph sync .
rem-graph check -p .
rem-graph flows check -p .
rem-graph terms check -p .
rem-graph affected src/pricing.ts -p . --filter 'tests/*'`;

export const SEARCH_DATA: LocalizedProductPage = {
  en: {
    slug: "search",
    hero: {
      eyebrow: "TERMS GATE + BM25/FTS5 + 32 MB OFFLINE EMBEDDINGS",
      title: "Speak your team's domain words. Land on exact symbols.",
      subtitle:
        "Combine deterministic Terms Gate (17% → 96% declared-phrase explore hit rate) with SQLite BM25/FTS5 lexical scoring and optional 32 MB CPU-only static embeddings (minishlab/potion-code-16M-v2) — zero API keys, zero LLM calls.",
      primaryCta: { label: "Download RemGraph", href: "/download" },
      secondaryCta: { label: "Read Benchmark Evidence", href: "/docs/dev/benchmark-comparison" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "terms-hybrid",
        alt: "RemGraph Terms Gate and hybrid search pipeline mapping domain phrases through terms.json, FTS5, and offline embeddings to exact symbols",
        caption:
          "Terms Gate resolves multilingual product vocabulary straight to exact symbol anchors before graph traversal.",
      },
    },
    stats: [
      { value: "17% → 96%", label: "explore hit rate on declared phrases" },
      { value: "1% → 85%", label: "declared definition in semantic top-5 with Terms" },
      { value: "32 MB", label: "Offline CPU model (potion-code-16M-v2)" },
      { value: "0 API keys", label: "100% local · opt-out via REM_GRAPH_SEMANTIC=0" },
    ],
    splits: [
      {
        eyebrow: "DETERMINISTIC TERMS GATE",
        title: "Bridge multilingual product language to exact code symbols",
        description:
          'Product tickets talk about "course stage" or "ansi escape stripping", while source files hold opaque identifiers. Declare one-line mappings in .rem-graph/terms.json so both developers and coding agents jump straight to the verified symbols.',
        bullets: [
          "Supports multilingual and diacritic-tolerant business phrases with zero LLM inference.",
          "CI-verified with rem-graph terms check -p .: exits non-zero whenever any mapped symbol goes missing or two phrases collide.",
          "Unambiguous term labels also appear automatically when reading a symbol via rem-graph node.",
          "Applies cleanly only when a declared phrase occurs — never distorts unrelated commit or identifier queries.",
        ],
        cta: { label: "Read Terms Reference →", href: "/docs/reference/cli" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            { id: "search-terms-json", title: ".rem-graph/terms.json", code: TERMS_JSON_SAMPLE },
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
          "Measured across 84 declared phrases (168 queries): explore hit rate rises from 17.3% to 96.4%, and the semantic top 5 holds the declared definition for 85.1% (1.2% without the term).",
          "Without the 32 MB model (REM_GRAPH_NO_MODEL=1) or with REM_GRAPH_SEMANTIC=0, search degrades cleanly to BM25/FTS5 + graph traversal.",
          "Graph-expanded answers: rem-graph explore follows callers and callees from matched anchors and returns verbatim disk source plus 3-hop blast radius.",
        ],
        cta: { label: "Inspect Benchmark Methodology →", href: "/docs/dev/benchmark-comparison" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "table",
          columns: ["Query Set (168 / 160 queries)", "With Terms", "Without Terms"],
          rows: [
            [
              { text: "Declared phrases: explore hit", strong: true },
              { text: "96.4% (0.964)", strong: true },
              { text: "17.3% (0.173)" },
            ],
            [
              { text: "Declared phrases: definition in semantic top-5", strong: true },
              { text: "85.1% (0.851)", strong: true },
              { text: "1.2% (0.012)" },
            ],
            [
              { text: "Held-out phrases: explore hit" },
              { text: "23.7% (0.237)" },
              { text: "23.7% (0.237)" },
            ],
            [
              { text: "60 commit tasks: anchor name recall" },
              { text: "57.7% (0.577)" },
              { text: "57.7% (0.577)" },
            ],
          ],
          note: "From docs/benchmark-comparison.md on a 39,451-file reference monorepo. Held-out phrases confirm Terms Gate never degrades non-matching queries. The semantic row is a later run on 13,528 indexed files; expected answers are the declared names, so it shows the mechanism, not accuracy on arbitrary questions.",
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
          blocks: [
            {
              id: "search-ci-check",
              title: "keep terms & flows current in CI",
              code: TOOLS_CI_CMD,
            },
          ],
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
          question: "How do teams keep terms.json from going stale?",
          answer:
            "Run rem-graph terms check -p . in CI. It checks every mapped symbol against the live index and exits non-zero if any symbol is missing or two phrases conflict.",
        },
      ],
    },
    cta: {
      eyebrow: "DETERMINISTIC DISCOVERY",
      title: "Lift explore hit rate from 17% to 96% in your team's words",
      subtitle:
        "Install RemGraph with the verified 32 MB offline model, add your first terms.json entries, and verify in CI.",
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
      secondaryCta: { label: "查看实测基准 (English)", href: "/docs/dev/benchmark-comparison" },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "terms-hybrid",
        alt: "RemGraph Terms Gate 与混合检索流水线：经由 terms.json、FTS5 与离线词向量将业务短语映射到精确符号",
        caption: "Terms Gate 在图遍历之前将多语言业务短语直接对齐到真实符号锚点。",
      },
    },
    stats: [
      { value: "17% → 96%", label: "启用 Terms 后已声明短语 explore 命中率" },
      { value: "1% → 85%", label: "启用 Terms 后 semantic Top-5 包含所声明定义的比例" },
      { value: "32 MB", label: "离线纯 CPU 模型（potion-code-16M-v2）" },
      { value: "零 API Key", label: "100% 本机运行 · 可随时 REM_GRAPH_SEMANTIC=0" },
    ],
    splits: [
      {
        eyebrow: "确定性术语网关 TERMS GATE",
        title: "将多语言产品术语直接映射到真实代码符号",
        description:
          "需求文档写的是业务词汇，源码里却是技术标识符。在 .rem-graph/terms.json 中写一行映射，开发者与 AI 编码助手就能零猜测直达对应代码符号。",
        bullets: [
          "支持多语言与拼写/变音容错短语，全程零 LLM 推理。",
          "在 CI 中运行 rem-graph terms check -p .：只要有映射符号失效或短语冲突即返回非零退出码。",
          "用 rem-graph node 查看符号时，无歧义的业务术语标签也会自动展示。",
          "仅在命中已声明短语时生效，绝不干扰其他提交或精确符号查询。",
        ],
        cta: { label: "查看 Terms 命令文档 (English) →", href: "/docs/reference/cli" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            { id: "search-terms-json", title: ".rem-graph/terms.json", code: TERMS_JSON_SAMPLE },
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
          "84 条已声明短语（168 次查询）实测：explore 命中率从 17.3% 跃升至 96.4%，semantic Top-5 包含所声明定义的比例从 1.2% 升至 85.1%。",
          "跳过 32 MB 模型（REM_GRAPH_NO_MODEL=1）或设 REM_GRAPH_SEMANTIC=0 时，无缝回退到 BM25/FTS5 + 调用图。",
          "基于锚点自动展开调用链：rem-graph explore 返回原文磁盘源码及 3 跳爆炸半径。",
        ],
        cta: { label: "阅读基准评测方法 (English) →", href: "/docs/dev/benchmark-comparison" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "table",
          columns: ["查询集（168 / 160 次）", "启用 Terms", "未启用 Terms"],
          rows: [
            [
              { text: "已声明短语：explore 命中率", strong: true },
              { text: "96.4% (0.964)", strong: true },
              { text: "17.3% (0.173)" },
            ],
            [
              { text: "已声明短语：semantic Top-5 包含定义", strong: true },
              { text: "85.1% (0.851)", strong: true },
              { text: "1.2% (0.012)" },
            ],
            [
              { text: "未声明保留短语：explore 命中" },
              { text: "23.7% (0.237)" },
              { text: "23.7% (0.237)" },
            ],
            [
              { text: "60 个真实提交任务：锚点召回" },
              { text: "57.7% (0.577)" },
              { text: "57.7% (0.577)" },
            ],
          ],
          note: "数据出自 docs/benchmark-comparison.md（39,451 文件参考仓库）。保留短语行验证 Terms 不会误伤非术语查询。semantic 一行来自后续测试（13,528 个已索引文件）；标准答案即所声明的符号名，说明机制有效，不代表任意问题的准确率。",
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
          blocks: [
            { id: "search-ci-check", title: "在 CI 持续守护术语与流程", code: TOOLS_CI_CMD },
          ],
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
          question: "如何避免 terms.json 随代码演进过期？",
          answer:
            "在 CI 中加入 rem-graph terms check -p .。它会核验每条映射的目标符号是否仍存在于实时索引中，缺失或冲突时立刻报错。",
        },
      ],
    },
    cta: {
      eyebrow: "确定性语义定位",
      title: "用团队自己的术语，把命中率从 17% 提到 96%",
      subtitle: "安装带校验的 RemGraph 与 32 MB 离线模型，写下首批 terms.json 并在 CI 中自动守护。",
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
      secondaryCta: {
        label: "Xem số liệu Benchmark (English)",
        href: "/docs/dev/benchmark-comparison",
      },
      theme: "light",
      visual: {
        kind: "flow",
        diagram: "terms-hybrid",
        alt: "Đường ống Terms Gate và tìm kiếm lai của RemGraph ánh xạ cụm từ nghiệp vụ qua terms.json, FTS5 và embedding ngoại tuyến tới đúng symbol",
        caption:
          "Terms Gate phân giải cụm từ sản phẩm đa ngôn ngữ thẳng tới neo symbol chính xác trước khi duyệt đồ thị.",
      },
    },
    stats: [
      { value: "17% → 96%", label: "Tỉ lệ trúng explore trên cụm từ khai báo" },
      { value: "1% → 85%", label: "Top-5 semantic chứa định nghĩa đã khai báo khi có Terms" },
      { value: "32 MB", label: "Mô hình CPU ngoại tuyến (potion-code-16M-v2)" },
      { value: "0 API key", label: "100% cục bộ · tắt được bằng REM_GRAPH_SEMANTIC=0" },
    ],
    splits: [
      {
        eyebrow: "TERMS GATE XÁC ĐỊNH",
        title: "Nối ngôn ngữ sản phẩm đa ngôn ngữ thẳng tới symbol mã nguồn",
        description:
          "Yêu cầu sản phẩm dùng thuật ngữ nghiệp vụ, còn mã nguồn lại đặt tên kỹ thuật khác hẳn. Khai báo ánh xạ một dòng trong .rem-graph/terms.json để cả lập trình viên lẫn coding agent nhảy thẳng tới đúng symbol.",
        bullets: [
          "Hỗ trợ cụm từ đa ngôn ngữ, chịu sai dấu, hoàn toàn không gọi LLM.",
          "Kiểm tra tự động trên CI với rem-graph terms check -p .: trả mã lỗi nếu symbol ánh xạ bị xóa hoặc hai cụm từ trùng nhau.",
          "Nhãn thuật ngữ rõ nghĩa cũng tự hiển thị khi đọc symbol bằng rem-graph node.",
          "Chỉ áp dụng khi xuất hiện cụm từ đã khai báo — không làm lệch các truy vấn tên hàm thông thường.",
        ],
        cta: { label: "Xem Tham chiếu Terms (English) →", href: "/docs/reference/cli" },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            { id: "search-terms-json", title: ".rem-graph/terms.json", code: TERMS_JSON_SAMPLE },
            {
              id: "search-terms-cli",
              title: "kiểm tra & truy vấn trên máy",
              code: SEARCH_CLI_SAMPLE,
            },
          ],
        },
      },
      {
        eyebrow: "TÌM KIẾM LAI BM25/FTS5 + EMBEDDING TĨNH",
        title: "Mức tăng độ chính xác đo thực tế trên monorepo — thuần CPU, ngoại tuyến",
        description:
          "RemGraph ghép xếp hạng SQLite FTS5 / BM25 với Semble chunking và bảng embedding tĩnh 32 MB giấy phép MIT minishlab/potion-code-16M-v2. Không cần GPU, không máy chủ vector, không gửi mã ra ngoài.",
        bullets: [
          "Đo trên 84 cụm từ khai báo (168 truy vấn): tỉ lệ trúng explore tăng từ 17.3% lên 96.4%, và tỉ lệ top-5 semantic chứa định nghĩa đã khai báo tăng từ 1.2% lên 85.1%.",
          "Khi bỏ qua mô hình 32 MB (REM_GRAPH_NO_MODEL=1) hoặc đặt REM_GRAPH_SEMANTIC=0, truy vấn tự hạ cấp mượt sang BM25/FTS5 + đồ thị.",
          "Mở rộng theo đồ thị: rem-graph explore lần theo callers/callees từ điểm neo để trả mã nguồn thực trên đĩa cùng vùng ảnh hưởng 3 bậc.",
        ],
        cta: {
          label: "Xem phương pháp đo Benchmark (English) →",
          href: "/docs/dev/benchmark-comparison",
        },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "table",
          columns: ["Tập truy vấn (168 / 160 lượt)", "Có Terms", "Không Terms"],
          rows: [
            [
              { text: "Cụm từ khai báo: trúng explore", strong: true },
              { text: "96.4% (0.964)", strong: true },
              { text: "17.3% (0.173)" },
            ],
            [
              { text: "Cụm từ khai báo: semantic top-5 chứa định nghĩa", strong: true },
              { text: "85.1% (0.851)", strong: true },
              { text: "1.2% (0.012)" },
            ],
            [
              { text: "Cụm từ ngoài bảng: trúng explore" },
              { text: "23.7% (0.237)" },
              { text: "23.7% (0.237)" },
            ],
            [
              { text: "60 tác vụ commit: độ phủ neo tên" },
              { text: "57.7% (0.577)" },
              { text: "57.7% (0.577)" },
            ],
          ],
          note: "Số liệu từ docs/benchmark-comparison.md trên monorepo 39,451 tệp. Hàng cụm từ ngoài bảng xác nhận Terms không làm giảm chất lượng truy vấn khác. Hàng semantic thuộc lần đo sau trên 13,528 tệp đã index; đáp án là tên đã khai báo, nên nó cho thấy cơ chế, không phải độ chính xác với câu hỏi bất kỳ.",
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
          blocks: [
            {
              id: "search-ci-check",
              title: "giữ terms & flows luôn khớp trong CI",
              code: TOOLS_CI_CMD,
            },
          ],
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
          question: "Làm sao tránh để terms.json bị cũ khi refactor?",
          answer:
            "Chạy rem-graph terms check -p . trong CI. Lệnh sẽ đối chiếu mọi symbol đã khai báo với index hiện tại và báo lỗi ngay nếu thiếu hoặc trùng cụm từ.",
        },
      ],
    },
    cta: {
      eyebrow: "ĐỊNH VỊ MÃ XÁC ĐỊNH",
      title: "Nâng tỉ lệ trúng explore từ 17% lên 96% bằng từ vựng dự án",
      subtitle:
        "Cài RemGraph cùng mô hình ngoại tuyến 32 MB đã kiểm SHA-256, khai báo terms.json và kiểm chứng ngay trên CI.",
      primaryCta: { label: "Tải xuống RemGraph →", href: "/download" },
      secondaryCta: { label: "Xem CLI & Công cụ MCP", href: "/tools" },
    },
  },
};
