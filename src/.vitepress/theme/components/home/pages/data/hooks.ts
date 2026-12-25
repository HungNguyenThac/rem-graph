import type { LocalizedProductPage } from "../product-types";

const HOOKS_INSTALL_CMD = `# Install MCP, project-local hooks, skill, and index in one command
rem-graph install --target=auto --yes --init

# Or target specific clients explicitly
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init

# Opt out of hooks only, or remove cleanly
rem-graph install --target=auto --no-hooks --yes
rem-graph uninstall --target=auto --yes`;

const HOOKS_READ_GUARD_SNIPPET = `# Triggered automatically when an agent reads > 250 lines or > 25,000 chars
# 1. For Markdown (.md): prints heading outline via:
rem-graph node docs/architecture.md --symbols-only --strict -p .

# 2. For code & Markdown slices:
#    MAX_READ_SLICE_LINES = 200
#    MAX_READ_CHARS       = 25_000`;

const HOOKS_SEARCH_GUARD_SNIPPET = `# Indexed source: Claude Code and Codex run the call with a note,
# Cursor and Antigravity deny it. The note names one call:
#   rg "createPayment" src/       -> rem_graph_callers / rem_graph_search
#   rg "refund|settle" src/       -> rem_graph_flow, then rem_graph_semantic
#   ls src/payments               -> rem_graph_explore
#   cat / sed on source           -> rem_graph_node, same file and lines
#   semantic with snippets        -> locations only, then rem_graph_node
# Left to shell: rg -F "literal text", rg on a located file`;

const HOOKS_PONYTAIL_SNIPPET = `# Self-contained coding-discipline hook (auto-dedupes global installs)
# Default mode: full
/ponytail lite      # build as asked, name the simpler alternative in 1 line
/ponytail full      # enforce stdlib/reuse ladder & shortest working diff
/ponytail ultra     # YAGNI-first, deletion before addition
stop ponytail       # turn off for the current session`;

const CLIENT_PILLS = [
  "Claude Code (.claude/)",
  "Antigravity (.agents/)",
  "Codex CLI (.codex/)",
  "Cursor (.cursor/)",
  "Grok Build (.cursor/)",
  "Node.js runtime",
];

export const HOOKS_DATA: LocalizedProductPage = {
  en: {
    slug: "hooks",
    hero: {
      eyebrow: "AGENT GUARD HOOKS · PROJECT-LOCAL",
      title: "Keep coding agents on the graph—not dumping whole files.",
      subtitle:
        "Three project-local hooks installed automatically by rem-graph install: search-method-guard steers structural grep to MCP, large-read-guard bounds oversized file reads with Markdown outlines, and ponytail enforces minimal-diff engineering discipline.",
      primaryCta: { label: "Read Hooks Guide", href: "/docs/guide/hooks" },
      secondaryCta: { label: "Install RemGraph", href: "/download" },
      theme: "dark",
      visual: {
        kind: "code",
        blocks: [
          {
            id: "hooks-hero-install",
            title: "one-command project-local hook setup",
            code: HOOKS_INSTALL_CMD,
          },
        ],
        note: "Project-local only: rem-graph install never edits ~/.claude.json or global configs, and preserves all sibling user hooks.",
      },
    },
    stats: [
      { value: "3 hooks", label: "search-method-guard · large-read-guard · ponytail" },
      { value: "4 clients", label: "Claude Code · Antigravity · Codex · Cursor / Grok Build" },
      { value: "250 / 200", label: "Line guard threshold & max bounded read slice" },
      { value: "0 global edits", label: "100% project-local · reversible via uninstall" },
    ],
    splits: [
      {
        eyebrow: "SEARCH-METHOD-GUARD",
        title: "Steer structural grep and noisy queries onto RemGraph tools.",
        description:
          "Installed on PreToolUse for Bash, Grep, rem_graph_explore, and rem_graph_semantic. Whenever an agent tries to run rg/grep across an indexed source tree, dump a large file via cat/head/tail, or misuse explore/semantic, the guard names the one RemGraph call to make. Claude Code and Codex still run the call, with that note beside the result; Cursor and Antigravity deny it.",
        bullets: [
          "Points structural rg/grep on indexed code to rem_graph_search, rem_graph_node, or rem_graph_callers (unindexed .md/.json/.yaml/.toml and single-file literal searches still pass).",
          "Flags single-symbol explore lookups (use rem_graph_node/callers) and lists of more than four names (use one rem_graph_node batch).",
          "Drops maxSnippetLines from semantic search (denied on Cursor and Antigravity) so agents locate first and read selectively.",
        ],
        cta: {
          label: "Inspect search-method-guard in Docs",
          href: "/docs/guide/hooks#1-search-method-guard",
        },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hooks-search-guard",
              title: "search-method-guard rules",
              code: HOOKS_SEARCH_GUARD_SNIPPET,
            },
          ],
          note: "Only activates inside an initialized project (.rem-graph/rem-graph.db or .rem-graph/layer.json present).",
        },
      },
      {
        eyebrow: "LARGE-READ-GUARD",
        title: "Cap oversized file reads and return Markdown outlines automatically.",
        description:
          "Large code and Markdown files quietly blow up agent context windows. large-read-guard intercepts Read (read_file/view_file in Antigravity) whenever a file exceeds 250 lines or 25,000 characters and guides the agent to read a bounded slice—or jump straight to a Markdown heading.",
        bullets: [
          "Hard bounds: LARGE_READ_LINES = 250, MAX_READ_SLICE_LINES = 200, MAX_READ_CHARS = 25,000 (protects against wide tables and minified files).",
          "For Markdown (.md) over budget, runs `rem-graph node <path> --symbols-only --strict` (1.5s budget) and embeds the heading outline directly in the response.",
          "Calculates the exact next fitting line range so the agent retries cleanly on the very next tool call.",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hooks-read-guard",
              title: "read.mjs thresholds & markdown outline",
              code: HOOKS_READ_GUARD_SNIPPET,
            },
          ],
          note: "Applies identically to shell file dumps (cat, head, tail, less, more, nl, bat) via search-method-guard.",
        },
      },
      {
        eyebrow: "PONYTAIL DISCIPLINE HOOK",
        title: "Built-in minimal-diff engineering discipline across every session.",
        description:
          "Alongside token guards, RemGraph bundles a self-contained Ponytail hook (adapted from DietrichGebert/ponytail, MIT) that activates on SessionStart, UserPromptSubmit/PreInvocation, and SubagentStart—reminding agents to reuse existing code, prefer stdlib/native features, and ship the shortest working diff.",
        bullets: [
          "Auto-dedupes if you already have Ponytail installed globally—no duplicate system instructions.",
          "Runtime modes: /ponytail lite, /ponytail full (default), /ponytail ultra, or stop ponytail / off.",
          "Zero external dependencies—runs on the same local Node.js runtime as the read and search guards.",
        ],
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hooks-ponytail",
              title: "ponytail.mjs runtime modes",
              code: HOOKS_PONYTAIL_SNIPPET,
            },
          ],
          note: "Pass --no-hooks to rem-graph install if you prefer MCP + skill without guard or discipline hooks.",
        },
      },
      {
        eyebrow: "MULTI-CLIENT ADAPTERS",
        title: "One core guard engine, wired natively into 4 agent ecosystems.",
        description:
          "Each coding agent speaks a slightly different hook schema. RemGraph ships thin client adapters so the exact same guard logic runs identically across Claude Code, Codex CLI, Antigravity IDE/CLI, and Cursor / Grok Build.",
        pills: CLIENT_PILLS,
        cta: {
          label: "View per-client file paths",
          href: "/docs/guide/hooks#installed-files-by-client",
        },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "table",
          columns: ["Client", "Config file", "Hook scripts directory", "Adapter"],
          rows: [
            [
              { text: "Claude Code", strong: true },
              { code: ".claude/settings.json" },
              { code: ".claude/hooks/rem-graph/" },
              { text: "Native (read.mjs, search-method-guard.mjs)" },
            ],
            [
              { text: "Codex CLI", strong: true },
              { code: ".codex/hooks.json" },
              { code: ".codex/hooks/rem-graph/" },
              { text: "Native (PreToolUse, SessionStart, UserPromptSubmit)" },
            ],
            [
              { text: "Antigravity", strong: true },
              { code: ".agents/hooks.json" },
              { code: ".agents/hooks/rem-graph/" },
              { code: "antigravity-adapter.mjs" },
            ],
            [
              { text: "Cursor / Grok Build", strong: true },
              { code: ".cursor/hooks.json" },
              { code: ".cursor/hooks/rem-graph/" },
              { code: "cursor-adapter.mjs" },
            ],
          ],
          note: "Running rem-graph install again updates only RemGraph's entries in place and leaves your own hooks untouched.",
        },
      },
    ],
    cards: {
      eyebrow: "WHY GUARD HOOKS MATTER",
      title: "Designed to steer, never to stall",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "TOKEN BUDGET",
          title: "Stop accidental full-file dumps",
          desc: "A single unbounded read on a 2,000-line file or minified bundle can waste tens of thousands of tokens. Bounds catch it before it enters context.",
        },
        {
          tag: "GRAPH-FIRST",
          title: "Advice at the moment of action",
          desc: "Prompts alone fade mid-session. PreToolUse guards catch structural rg/grep and remind agents of the exact RemGraph tool at the moment of action.",
        },
        {
          tag: "SAFE & REVERSIBLE",
          title: "Project-local & idempotent",
          desc: "Hooks only enforce inside initialized projects, fail open on parse errors, preserve sibling user hooks, and uninstall cleanly with one command.",
        },
      ],
    },
    faq: {
      eyebrow: "HOOKS FAQ",
      title: "Common questions about Agent Guard Hooks",
      items: [
        {
          question: "Do the hooks block searches in projects that do not use RemGraph?",
          answer:
            "No. Both search-method-guard and large-read-guard check for an initialized project (.rem-graph/rem-graph.db or .rem-graph/layer.json) first and immediately allow everything outside initialized repositories.",
        },
        {
          question: "Can I install MCP and skills without installing hooks?",
          answer:
            "Yes. Run `rem-graph install --target=auto --no-hooks --yes` to wire MCP servers, skills, and root instructions without writing any hook scripts.",
        },
        {
          question: "What runtime do the hooks require?",
          answer:
            "Node.js (`node` on PATH) is required to run the `.mjs` hook scripts. Zero npm packages or network calls are needed—the scripts use Node.js built-ins only.",
        },
        {
          question:
            "Will `rem-graph install` overwrite my existing hooks in `.claude/settings.json`?",
          answer:
            "No. The installer only manages entries carrying the `rem-graph` hook directory marker and leaves all sibling user-authored hooks and MCP servers intact.",
        },
      ],
    },
    cta: {
      eyebrow: "GET STARTED",
      title: "Enable MCP + Agent Guard Hooks in one command.",
      subtitle:
        "Run `rem-graph install --target=auto --yes --init` from your repository root and keep every agent session fast, focused, and graph-first.",
      primaryCta: { label: "Read Hooks Guide", href: "/docs/guide/hooks" },
      secondaryCta: { label: "Connect Coding Agents", href: "/docs/guide/agents" },
    },
  },
  vi: {
    slug: "hooks",
    hero: {
      eyebrow: "AGENT GUARD HOOKS · CẤP DỰ ÁN",
      title: "Giữ coding agent đi trên đồ thị — không đổ cả file vào ngữ cảnh.",
      subtitle:
        "Ba hook cấp dự án được cài tự động qua `rem-graph install`: `search-method-guard` điều hướng grep cấu trúc sang MCP, `large-read-guard` giới hạn lượt đọc file lớn kèm mục lục Markdown, và `ponytail` giữ kỷ luật viết diff tối giản.",
      primaryCta: { label: "Đọc hướng dẫn Hooks", href: "/vi/docs/guide/hooks" },
      secondaryCta: { label: "Cài đặt RemGraph", href: "/vi/download" },
      theme: "dark",
      visual: {
        kind: "code",
        blocks: [
          {
            id: "hooks-hero-install-vi",
            title: "cài đặt hook cấp dự án trong một lệnh",
            code: HOOKS_INSTALL_CMD,
          },
        ],
        note: "Chỉ ghi cấp dự án: `rem-graph install` không bao giờ sửa `~/.claude.json` hay cấu hình global và giữ nguyên mọi hook sẵn có của bạn.",
      },
    },
    stats: [
      { value: "3 hooks", label: "search-method-guard · large-read-guard · ponytail" },
      { value: "4 clients", label: "Claude Code · Antigravity · Codex · Cursor / Grok Build" },
      { value: "250 / 200", label: "Ngưỡng dòng cảnh báo & kích thước slice đọc tối đa" },
      { value: "0 sửa global", label: "100% cấp dự án · gỡ sạch bằng uninstall" },
    ],
    splits: [
      {
        eyebrow: "SEARCH-METHOD-GUARD",
        title: "Điều hướng grep cấu trúc và truy vấn nhiễu sang công cụ RemGraph.",
        description:
          "Chạy ở `PreToolUse` cho `Bash`, `Grep`, `rem_graph_explore` và `rem_graph_semantic`. Khi agent định chạy `rg`/`grep` trên cây mã nguồn đã index, đổ file lớn bằng `cat`/`head`/`tail`, hoặc dùng sai `explore`/`semantic`, hook nêu đúng một lệnh RemGraph cần gọi. Claude Code và Codex vẫn chạy lệnh, kèm lời nhắc cạnh kết quả; Cursor và Antigravity từ chối lệnh.",
        bullets: [
          "Điều hướng `rg`/`grep` cấu trúc trên mã nguồn đã index sang `rem_graph_search`, `rem_graph_node` hoặc `rem_graph_callers` (vẫn cho phép tìm trên `.md`/`.json`/`.yaml`/`.toml` chưa index hoặc chuỗi literal trong 1 file cụ thể).",
          "Nhắc khi gọi `explore` với 1 symbol đơn lẻ (dùng `rem_graph_node`/`callers`) hoặc liệt kê quá 4 tên (dùng một batch `rem_graph_node`).",
          "Bỏ `maxSnippetLines` khỏi `semantic` (Cursor và Antigravity thì từ chối) để agent định vị trước rồi mới đọc có chọn lọc.",
        ],
        cta: {
          label: "Xem chi tiết search-method-guard",
          href: "/vi/docs/guide/hooks#1-search-method-guard",
        },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hooks-search-guard-vi",
              title: "quy tắc của search-method-guard",
              code: HOOKS_SEARCH_GUARD_SNIPPET,
            },
          ],
          note: "Chỉ kích hoạt trong dự án đã khởi tạo (có `.rem-graph/rem-graph.db` hoặc `.rem-graph/layer.json`).",
        },
      },
      {
        eyebrow: "LARGE-READ-GUARD",
        title: "Giới hạn lượt đọc file lớn và tự trả về mục lục Markdown.",
        description:
          "Đọc trọn vẹn file code hoặc tài liệu Markdown dài dễ làm tràn cửa sổ ngữ cảnh của agent. `large-read-guard` can thiệp `Read` (`read_file`/`view_file` trên Antigravity) khi vượt quá 250 dòng hoặc 25.000 ký tự và hướng dẫn đọc theo lát cắt hợp lý — hoặc nhảy thẳng tới tiêu đề Markdown cần thiết.",
        bullets: [
          "Ngưỡng cứng: `LARGE_READ_LINES = 250`, `MAX_READ_SLICE_LINES = 200`, `MAX_READ_CHARS = 25_000` (chống tràn từ bảng rộng hoặc file nén minified).",
          "Với file Markdown (`.md`) vượt ngưỡng, tự gọi `rem-graph node <path> --symbols-only --strict` (giới hạn 1.5s) và nhúng luôn outline tiêu đề vào phản hồi.",
          "Tính sẵn khoảng dòng vừa vặn kế tiếp để agent gọi lại thành công ngay ở bước sau.",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hooks-read-guard-vi",
              title: "ngưỡng read.mjs & outline Markdown",
              code: HOOKS_READ_GUARD_SNIPPET,
            },
          ],
          note: "Áp dụng đồng nhất cho các lệnh xem file trong shell (`cat`, `head`, `tail`, `less`, `more`, `nl`, `bat`) qua `search-method-guard`.",
        },
      },
      {
        eyebrow: "PONYTAIL DISCIPLINE HOOK",
        title: "Kỷ luật viết code tối giản tích hợp sẵn trong mọi phiên làm việc.",
        description:
          "Song song với lớp bảo vệ token, RemGraph tích hợp sẵn hook Ponytail tự đóng gói (dựa trên `DietrichGebert/ponytail`, giấy phép MIT) chạy ở `SessionStart`, `UserPromptSubmit`/`PreInvocation` và `SubagentStart` — nhắc agent tái sử dụng code sẵn có, ưu tiên stdlib/native và giữ diff ngắn nhất có thể.",
        bullets: [
          "Tự nhận diện và chống trùng lặp nếu máy bạn đã cài Ponytail ở cấp global.",
          "Chuyển chế độ linh hoạt khi đang chạy: `/ponytail lite`, `/ponytail full` (mặc định), `/ponytail ultra`, hoặc `stop ponytail` / `off`.",
          "Không cần gói npm ngoài — dùng chung runtime Node.js cục bộ với hai hook guard.",
        ],
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hooks-ponytail-vi",
              title: "các chế độ chạy của ponytail.mjs",
              code: HOOKS_PONYTAIL_SNIPPET,
            },
          ],
          note: "Thêm `--no-hooks` khi chạy `rem-graph install` nếu bạn chỉ muốn cài MCP và skill.",
        },
      },
      {
        eyebrow: "ADAPTER ĐA CLIENT",
        title: "Một lõi guard thống nhất, gắn gốc vào 4 hệ sinh thái coding agent.",
        description:
          "Mỗi coding agent dùng một định dạng sự kiện hook khác nhau. RemGraph cung cấp adapter mỏng để cùng một logic bảo vệ chạy nhất quán trên Claude Code, Codex CLI, Antigravity IDE/CLI và Cursor / Grok Build.",
        pills: CLIENT_PILLS,
        cta: {
          label: "Xem đường dẫn tệp theo từng client",
          href: "/vi/docs/guide/hooks#tệp-được-cài-theo-từng-client",
        },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "table",
          columns: ["Client", "Tệp cấu hình", "Thư mục script hook", "Adapter"],
          rows: [
            [
              { text: "Claude Code", strong: true },
              { code: ".claude/settings.json" },
              { code: ".claude/hooks/rem-graph/" },
              { text: "Gốc (read.mjs, search-method-guard.mjs)" },
            ],
            [
              { text: "Codex CLI", strong: true },
              { code: ".codex/hooks.json" },
              { code: ".codex/hooks/rem-graph/" },
              { text: "Gốc (PreToolUse, SessionStart, UserPromptSubmit)" },
            ],
            [
              { text: "Antigravity", strong: true },
              { code: ".agents/hooks.json" },
              { code: ".agents/hooks/rem-graph/" },
              { code: "antigravity-adapter.mjs" },
            ],
            [
              { text: "Cursor / Grok Build", strong: true },
              { code: ".cursor/hooks.json" },
              { code: ".cursor/hooks/rem-graph/" },
              { code: "cursor-adapter.mjs" },
            ],
          ],
          note: "Chạy lại `rem-graph install` chỉ cập nhật phần của RemGraph tại chỗ và giữ nguyên toàn bộ hook khác của bạn.",
        },
      },
    ],
    cards: {
      eyebrow: "VÌ SAO GUARD HOOKS QUAN TRỌNG",
      title: "Thiết kế để điều hướng, không làm nghẽn luồng việc",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "NGÂN SÁCH TOKEN",
          title: "Chặn đổ cả file lớn ngoài ý muốn",
          desc: "Một lần đọc không giới hạn file 2.000 dòng hoặc bundle nén có thể tiêu tốn hàng chục nghìn token. Guard chặn ngay trước khi lọt vào ngữ cảnh.",
        },
        {
          tag: "ƯU TIÊN ĐỒ THỊ",
          title: "Biến hướng dẫn thành cơ chế tự động",
          desc: "Lời nhắc trong prompt dễ bị quên giữa phiên dài. Guard `PreToolUse` bắt đúng lúc agent gọi `rg`/`grep` và chỉ rõ công cụ RemGraph cần dùng.",
        },
        {
          tag: "AN TOÀN & DỄ GỠ",
          title: "Cấp dự án & lũy đẳng",
          desc: "Chỉ chạy trong dự án đã lập index, tự mở (`allow`) khi gặp lỗi phân tích, bảo toàn hook sẵn có và gỡ sạch chỉ bằng một lệnh `uninstall`.",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP",
      title: "Giải đáp về Agent Guard Hooks",
      items: [
        {
          question: "Hook có chặn tìm kiếm trong các dự án không dùng RemGraph không?",
          answer:
            "Không. Cả `search-method-guard` lẫn `large-read-guard` đều kiểm tra xem dự án đã khởi tạo (`.rem-graph/rem-graph.db` hoặc `.rem-graph/layer.json`) hay chưa và cho qua ngay lập tức ở ngoài dự án đã index.",
        },
        {
          question: "Có thể cài MCP và skill mà không cài hook được không?",
          answer:
            "Có. Chạy `rem-graph install --target=auto --no-hooks --yes` để thiết lập MCP, skill và tài liệu hướng dẫn gốc mà không ghi bất kỳ tệp hook nào.",
        },
        {
          question: "Hook cần môi trường chạy nào?",
          answer:
            "Chỉ cần Node.js (`node` có trên `PATH`) để chạy các tệp `.mjs`. Không cần cài gói npm ngoài hay kết nối mạng.",
        },
        {
          question:
            "`rem-graph install` có ghi đè các hook tôi đã tự viết trong `.claude/settings.json` không?",
          answer:
            "Không. Trình cài đặt chỉ quản lý các mục mang dấu thư mục hook của `rem-graph` và giữ nguyên mọi hook cũng như MCP server khác của bạn.",
        },
      ],
    },
    cta: {
      eyebrow: "BẮT ĐẦU NGAY",
      title: "Bật MCP + Agent Guard Hooks chỉ trong một lệnh.",
      subtitle:
        "Chạy `rem-graph install --target=auto --yes --init` tại thư mục gốc dự án để mọi phiên coding agent luôn nhanh, gọn và đi đúng trên đồ thị.",
      primaryCta: { label: "Đọc hướng dẫn Hooks", href: "/vi/docs/guide/hooks" },
      secondaryCta: { label: "Kết nối Coding Agents", href: "/vi/docs/guide/agents" },
    },
  },
  zh: {
    slug: "hooks",
    hero: {
      eyebrow: "AGENT 守护钩子 · 项目级",
      title: "让编码助手始终沿代码图谱工作——不再整文件倾倒上下文。",
      subtitle:
        "由 `rem-graph install` 自动安装的三套项目级钩子：`search-method-guard` 将结构化 grep 引导至 MCP，`large-read-guard` 限制大文件读取并返回 Markdown 大纲，`ponytail` 持续执行最小改动编码纪律。",
      primaryCta: { label: "阅读 Hooks 指南", href: "/zh/docs/guide/hooks" },
      secondaryCta: { label: "安装 RemGraph", href: "/zh/download" },
      theme: "dark",
      visual: {
        kind: "code",
        blocks: [
          {
            id: "hooks-hero-install-zh",
            title: "一条命令完成项目级钩子配置",
            code: HOOKS_INSTALL_CMD,
          },
        ],
        note: "严格限定项目本地：`rem-graph install` 绝不修改 `~/.claude.json` 等全局配置，并完整保留你原有的其他钩子。",
      },
    },
    stats: [
      { value: "3 套钩子", label: "search-method-guard · large-read-guard · ponytail" },
      { value: "4 大客户端", label: "Claude Code · Antigravity · Codex · Cursor / Grok Build" },
      { value: "250 / 200", label: "大文件行数拦截阈值与单次切片上限" },
      { value: "0 全局修改", label: "100% 项目级 · 支持 uninstall 一键卸载" },
    ],
    splits: [
      {
        eyebrow: "SEARCH-METHOD-GUARD",
        title: "将结构化 grep 与高噪声查询精准引导到 RemGraph 工具。",
        description:
          "挂载于 `Bash`、`Grep`、`rem_graph_explore` 与 `rem_graph_semantic` 的 `PreToolUse` 阶段。当助手试图在已索引源码树上跑 `rg`/`grep`、用 `cat`/`head`/`tail` 倾倒大文件，或误用 `explore`/`semantic` 时，钩子会给出唯一应当调用的 RemGraph 命令。Claude Code 与 Codex 照常执行并在结果旁附上提示；Cursor 与 Antigravity 则拒绝该调用。",
        bullets: [
          "将已索引代码树上的结构化 `rg`/`grep` 引导至 `rem_graph_search`、`rem_graph_node` 或 `rem_graph_callers`（未索引的 `.md`/`.json`/`.yaml`/`.toml` 及单文件字面搜索照常放行）。",
          "标记仅含单个符号名的 `explore` 查询（改用 `rem_graph_node`/`callers`）及列出超过 4 个名称的查询（改用一次 `rem_graph_node` 批量调用）。",
          "去除 `semantic` 的 `maxSnippetLines`（Cursor 与 Antigravity 则拒绝），先定位再按需读取。",
        ],
        cta: {
          label: "查看 search-method-guard 详解",
          href: "/zh/docs/guide/hooks#1-search-method-guard",
        },
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hooks-search-guard-zh",
              title: "search-method-guard 核心规则",
              code: HOOKS_SEARCH_GUARD_SNIPPET,
            },
          ],
          note: "仅在已初始化的 RemGraph 项目（存在 `.rem-graph/rem-graph.db` 或 `.rem-graph/layer.json`）内生效。",
        },
      },
      {
        eyebrow: "LARGE-READ-GUARD",
        title: "限制大文件整读，并自动附带 Markdown 标题大纲。",
        description:
          "直接读取长源码或长文档会迅速撑爆上下文窗口。`large-read-guard` 在文件超过 250 行或 25,000 字符时拦截 `Read`（Antigravity 中为 `read_file`/`view_file`），引导助手按合理切片读取——或直接跳转到目标 Markdown 章节。",
        bullets: [
          "硬性边界：`LARGE_READ_LINES = 250`、`MAX_READ_SLICE_LINES = 200`、`MAX_READ_CHARS = 25_000`（防止超宽表格或压缩文件灌爆上下文）。",
          "遇到超限 Markdown（`.md`）时，自动调用 `rem-graph node <path> --symbols-only --strict`（1.5 秒上限）并在拦截提示中直接附带标题大纲。",
          "自动计算下一段可安全读取的行区间，让助手在下一次调用即可命中。",
        ],
        reverse: true,
        theme: "surface",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hooks-read-guard-zh",
              title: "read.mjs 阈值与 Markdown 大纲",
              code: HOOKS_READ_GUARD_SNIPPET,
            },
          ],
          note: "通过 `search-method-guard` 对 Shell 文件查看命令（`cat`、`head`、`tail`、`less`、`more`、`nl`、`bat`）同样生效。",
        },
      },
      {
        eyebrow: "PONYTAIL 编码纪律钩子",
        title: "在每次会话中内置最小改动工程纪律。",
        description:
          "除了上下文防爆钩子，RemGraph 还内置了独立封装的 Ponytail 钩子（改编自 `DietrichGebert/ponytail`，MIT 许可），在 `SessionStart`、`UserPromptSubmit`/`PreInvocation` 与 `SubagentStart` 注入精简开发原则——优先复用现有代码、标准库与最小可行 diff。",
        bullets: [
          "自动检测全局 Ponytail 安装并去重，避免重复注入系统提示。",
          "支持会话内随时切换强度：`/ponytail lite`、`/ponytail full`（默认）、`/ponytail ultra`，或 `stop ponytail` / `off`。",
          "零外部依赖，与读取/检索守卫共用本机 Node.js 运行时。",
        ],
        theme: "light",
        visual: {
          kind: "code",
          blocks: [
            {
              id: "hooks-ponytail-zh",
              title: "ponytail.mjs 运行模式",
              code: HOOKS_PONYTAIL_SNIPPET,
            },
          ],
          note: "如仅需 MCP 与 Skill 而不启用钩子，可在执行 `rem-graph install` 时附加 `--no-hooks`。",
        },
      },
      {
        eyebrow: "多客户端适配层",
        title: "一套核心守卫逻辑，原生接入 4 大编码助手生态。",
        description:
          "不同客户端的钩子协议略有差异。RemGraph 提供轻量适配脚本，确保完全一致的守卫规则无缝运行在 Claude Code、Codex CLI、Antigravity IDE/CLI 与 Cursor / Grok Build 上。",
        pills: CLIENT_PILLS,
        cta: { label: "查看各客户端安装路径", href: "/zh/docs/guide/hooks#各客户端安装文件清单" },
        reverse: true,
        theme: "surface",
        visual: {
          kind: "table",
          columns: ["客户端", "配置文件", "钩子脚本目录", "适配器"],
          rows: [
            [
              { text: "Claude Code", strong: true },
              { code: ".claude/settings.json" },
              { code: ".claude/hooks/rem-graph/" },
              { text: "原生（read.mjs、search-method-guard.mjs）" },
            ],
            [
              { text: "Codex CLI", strong: true },
              { code: ".codex/hooks.json" },
              { code: ".codex/hooks/rem-graph/" },
              { text: "原生（PreToolUse、SessionStart、UserPromptSubmit）" },
            ],
            [
              { text: "Antigravity", strong: true },
              { code: ".agents/hooks.json" },
              { code: ".agents/hooks/rem-graph/" },
              { code: "antigravity-adapter.mjs" },
            ],
            [
              { text: "Cursor / Grok Build", strong: true },
              { code: ".cursor/hooks.json" },
              { code: ".cursor/hooks/rem-graph/" },
              { code: "cursor-adapter.mjs" },
            ],
          ],
          note: "重复运行 `rem-graph install` 只会原地更新 RemGraph 条目，绝不影响你的自定义钩子。",
        },
      },
    ],
    cards: {
      eyebrow: "为什么需要守护钩子",
      title: "只做精准引导，绝不拖慢流程",
      theme: "light",
      cols: 3,
      items: [
        {
          tag: "TOKEN 预算",
          title: "拦截意外的全文件倾倒",
          desc: "一次无界读取 2,000 行源码或压缩包就可能浪费数万 Token。硬阈值在进入上下文前即时拦截。",
        },
        {
          tag: "图谱优先",
          title: "让规范真正落地执行",
          desc: "纯提示词在长对话中容易失效。`PreToolUse` 钩子在调用瞬间捕获结构化 `rg`/`grep`，提示最合适的 RemGraph 工具。",
        },
        {
          tag: "安全可逆",
          title: "项目本地且幂等",
          desc: "仅在已索引项目中生效，解析异常时默认放行，保留原有用户钩子，一条 `uninstall` 命令即可干净卸载。",
        },
      ],
    },
    faq: {
      eyebrow: "常见问题",
      title: "关于 Agent 守护钩子的常见解答",
      items: [
        {
          question: "钩子会影响未使用 RemGraph 的其他项目吗？",
          answer:
            "不会。`search-method-guard` 与 `large-read-guard` 都会先检测是否存在已初始化的索引（`.rem-graph/rem-graph.db` 或 `.rem-graph/layer.json`），未初始化目录一律直接放行。",
        },
        {
          question: "可以只安装 MCP 和 Skill 而不安装钩子吗？",
          answer:
            "可以。运行 `rem-graph install --target=auto --no-hooks --yes` 即可跳过钩子脚本，仅配置 MCP、Skill 与根目录指令。",
        },
        {
          question: "运行这些钩子需要什么环境？",
          answer:
            "仅需本机 `PATH` 中可用的 Node.js（`node`）。所有 `.mjs` 脚本只依赖 Node.js 内置模块，无需安装 npm 包，也不产生网络请求。",
        },
        {
          question: "`rem-graph install` 会覆盖我在 `.claude/settings.json` 中自建的钩子吗？",
          answer:
            "不会。安装器仅管理包含 `rem-graph` 钩子目录标记的条目，完整保留其他自定义钩子与 MCP 服务配置。",
        },
      ],
    },
    cta: {
      eyebrow: "立即开始",
      title: "一条命令同时启用 MCP 与 Agent 守护钩子。",
      subtitle:
        "在仓库根目录执行 `rem-graph install --target=auto --yes --init`，让每一次 AI 编程会话都保持快速、聚焦、图谱优先。",
      primaryCta: { label: "阅读 Hooks 指南", href: "/zh/docs/guide/hooks" },
      secondaryCta: { label: "接入编码助手", href: "/zh/docs/guide/agents" },
    },
  },
};
