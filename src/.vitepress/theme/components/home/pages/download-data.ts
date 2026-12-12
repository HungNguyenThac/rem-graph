import type { HomeLocale } from "../data";
import type { FaqItem } from "../primitives/FaqAccordion.vue";

export type InstallTabId = "unix" | "windows" | "archives" | "cargo";

export interface CodeBlockItem {
  id: string;
  title: string;
  code: string;
}

export interface InstallTabContent {
  id: InstallTabId;
  label: string;
  lead: string;
  note: string;
  commands: CodeBlockItem[];
  showArchiveTable?: boolean;
}

export interface ArchiveTargetRow {
  platform: string;
  target: string;
  archive: string;
  notes: string;
}

export interface DownloadCopy {
  hero: {
    eyebrow: string;
    title: string;
    subtitle: string;
    primaryCta: string;
    secondaryCta: string;
  };
  stats: Array<{ value: string; label: string }>;
  tabs: {
    eyebrow: string;
    heading: string;
    tablistLabel: string;
    copyLabel: string;
    copiedLabel: string;
    copiedAnnouncement: string;
    items: InstallTabContent[];
    archiveColumns: [string, string, string, string];
    archiveRows: ArchiveTargetRow[];
    releasesLinkLabel: string;
  };
  model: {
    eyebrow: string;
    title: string;
    description: string;
    bullets: string[];
    ctaLabel: string;
    codeTitle: string;
    code: string;
    note: string;
  };
  verify: {
    eyebrow: string;
    title: string;
    description: string;
    steps: Array<{ tag: string; title: string; desc: string; cmdId: string; cmd: string }>;
  };
  faq: {
    eyebrow: string;
    title: string;
    items: FaqItem[];
  };
  cta: {
    eyebrow: string;
    title: string;
    subtitle: string;
    primaryLabel: string;
    secondaryLabel: string;
  };
}

const UNIX_CMD =
  "curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh";
const UNIX_PIN_CMD =
  "curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.sh \\\n  | REM_GRAPH_VERSION=vX.Y.Z sh";
const WIN_CMD =
  "irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex";
const WIN_PIN_CMD =
  '$env:REM_GRAPH_VERSION = "vX.Y.Z"\nirm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.ps1 | iex';
const VERIFY_ARCHIVE_CMD =
  "sha256sum -c SHA256SUMS --ignore-missing\ngh attestation verify rem-graph-X.Y.Z-x86_64-unknown-linux-musl.tar.gz \\\n  --repo HungNguyenThac/rem-graph \\\n  --signer-workflow HungNguyenThac/rem-graph/.github/workflows/release.yml \\\n  --deny-self-hosted-runners";
const CARGO_CMD =
  "cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs";
const MODEL_OPT_CMD =
  '# Skip the 32 MB model during install:\ncurl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh \\\n  | REM_GRAPH_NO_MODEL=1 sh\n\n# Or run explore on graph + BM25 only at query time:\nREM_GRAPH_SEMANTIC=0 rem-graph explore "checkout flow" -p .';

const ARCHIVE_TARGETS_EN: ArchiveTargetRow[] = [
  {
    platform: "Linux x86_64",
    target: "x86_64-unknown-linux-musl",
    archive: ".tar.gz",
    notes: "Static musl binary (no libc dependency)",
  },
  {
    platform: "Linux ARM64",
    target: "aarch64-unknown-linux-musl",
    archive: ".tar.gz",
    notes: "Static musl binary (no libc dependency)",
  },
  {
    platform: "macOS Intel",
    target: "x86_64-apple-darwin",
    archive: ".tar.gz",
    notes: "Signed release archive + SHA256SUMS",
  },
  {
    platform: "macOS Apple Silicon",
    target: "aarch64-apple-darwin",
    archive: ".tar.gz",
    notes: "Native M-series binary + SHA256SUMS",
  },
  {
    platform: "Windows x86_64",
    target: "x86_64-pc-windows-msvc",
    archive: ".zip",
    notes: "Native rem-graph.exe (MSVC)",
  },
  {
    platform: "Windows ARM64",
    target: "aarch64-pc-windows-msvc",
    archive: ".zip",
    notes: "Native rem-graph.exe (ARM64)",
  },
];

export const DOWNLOAD_COPY: Record<HomeLocale, DownloadCopy> = {
  en: {
    hero: {
      eyebrow: "INSTALL REMGRAPH · MIT OPEN SOURCE",
      title: "One Rust binary. Zero cloud setup.",
      subtitle:
        "Install RemGraph with automatic SHA-256 verification on Linux, macOS, or Windows. Bundled SQLite/FTS5, 38 language extractors, Layer-Lens multi-worktree isolation, and native MCP ship inside a single executable.",
      primaryCta: "Follow Quick Start",
      secondaryCta: "Read full Install Guide",
    },
    stats: [
      { value: "6 targets", label: "Linux, macOS & Windows archives" },
      { value: "SHA-256", label: "Verified against release SHA256SUMS" },
      { value: "32 MB", label: "Optional offline potion-code-16M-v2" },
      { value: "MIT", label: "Free & open source · zero telemetry" },
    ],
    tabs: {
      eyebrow: "CHOOSE YOUR PLATFORM",
      heading: "Install RemGraph in one command",
      tablistLabel: "Install methods by platform",
      copyLabel: "Copy",
      copiedLabel: "Copied",
      copiedAnnouncement: "Command copied to clipboard",
      releasesLinkLabel: "Browse GitHub Releases →",
      archiveColumns: ["Platform", "Target Triple", "Archive", "Build Notes"],
      archiveRows: ARCHIVE_TARGETS_EN,
      items: [
        {
          id: "unix",
          label: "Linux / macOS",
          lead: "Picks your platform archive automatically, verifies its SHA-256 against SHA256SUMS before unpacking, and installs rem-graph into $HOME/.local/bin.",
          note: "Requires curl or wget, tar, and sha256sum or shasum. Set REM_GRAPH_INSTALL_DIR to install elsewhere. The script never edits your shell profile.",
          commands: [
            { id: "unix-latest", title: "sh · latest release", code: UNIX_CMD },
            { id: "unix-pin", title: "sh · reproducible pinned version", code: UNIX_PIN_CMD },
          ],
        },
        {
          id: "windows",
          label: "Windows (PowerShell)",
          lead: "For PowerShell 5.1 or later. Verifies SHA-256 checksums, installs rem-graph.exe into %LOCALAPPDATA%\\Programs\\rem-graph, and adds it to your user PATH.",
          note: "Open a new terminal for the updated PATH to apply. Set REM_GRAPH_INSTALL_DIR to override the destination. In Git Bash, MSYS2, or Cygwin, run the PowerShell script instead.",
          commands: [
            { id: "win-latest", title: "powershell · latest release", code: WIN_CMD },
            { id: "win-pin", title: "powershell · reproducible pinned version", code: WIN_PIN_CMD },
          ],
        },
        {
          id: "archives",
          label: "Prebuilt Archives & SHA-256",
          lead: "Every GitHub Release ships six platform archives, a signed SHA256SUMS manifest, and GitHub build provenance attestations.",
          note: "Linux builds are statically linked against musl and require no system libraries. Extract the archive and place rem-graph on your PATH.",
          showArchiveTable: true,
          commands: [
            {
              id: "archive-verify",
              title: "verify SHA-256 & release provenance",
              code: VERIFY_ARCHIVE_CMD,
            },
          ],
        },
        {
          id: "cargo",
          label: "Cargo (Source)",
          lead: "Compile directly from the Git repository with a Rust toolchain and a C compiler (SQLite and all tree-sitter grammars build from source).",
          note: "Package name is rem-graph-rs; the installed binary is rem-graph. Not published on crates.io. Tested toolchain version is pinned in rust-toolchain.toml.",
          commands: [{ id: "cargo-install", title: "cargo · build from source", code: CARGO_CMD }],
        },
      ],
    },
    model: {
      eyebrow: "OPTIONAL OFFLINE EMBEDDINGS",
      title: "32 MB static semantic model — verified & opt-out",
      description:
        "Both installers optionally download minishlab/potion-code-16M-v2 (~32 MB, MIT licensed) from a pinned revision to add CPU-only embeddings for plain-language explore and semantic queries.",
      bullets: [
        "Every file is checked against SHA-256 hashes embedded in the installer before placement.",
        "Stored in ${XDG_DATA_HOME:-$HOME/.local/share}/rem-graph/models/potion-code-16M-v2 (%LOCALAPPDATA%\\rem-graph\\models\\potion-code-16M-v2 on Windows); override via REM_GRAPH_MODEL_PATH.",
        "Skips download automatically if a verified copy already exists locally or in your Hugging Face cache.",
        "100% optional: pass REM_GRAPH_NO_MODEL=1 or set REM_GRAPH_SEMANTIC=0 to run purely on graph + BM25/FTS5.",
      ],
      ctaLabel: "Explore Terms Gate & Hybrid Search",
      codeTitle: "optional model flags",
      code: MODEL_OPT_CMD,
      note: "A failed or skipped model download never blocks installation — RemGraph runs cleanly without it and embeds chunks automatically if added later.",
    },
    verify: {
      eyebrow: "FIRST TWO MINUTES",
      title: "Verify, index, and connect your coding agents",
      description:
        "Three local commands go from fresh install to deterministic code graph context in your terminal and MCP agents.",
      steps: [
        {
          tag: "STEP 01",
          title: "Confirm the binary",
          desc: "Check that rem-graph is on your PATH and prints the installed release version.",
          cmdId: "step-version",
          cmd: "rem-graph --version",
        },
        {
          tag: "STEP 02",
          title: "Index your repository",
          desc: "Creates .rem-graph/ (with its own .gitignore) and parses every supported source file locally.",
          cmdId: "step-init",
          cmd: "rem-graph init . && rem-graph status .",
        },
        {
          tag: "STEP 03",
          title: "Wire up 15+ MCP agents",
          desc: "Detects Claude Code, Cursor, Codex CLI, OpenCode, Zed, Copilot and more without touching other MCP entries.",
          cmdId: "step-mcp",
          cmd: "rem-graph install --yes && rem-graph skill install",
        },
      ],
    },
    faq: {
      eyebrow: "INSTALL FAQ",
      title: "Common installation questions",
      items: [
        {
          question: "How do I update RemGraph to a new release?",
          answer:
            "Re-run the same install script (or cargo install command). It replaces the binary with full SHA-256 verification and reuses your verified local embedding model. If a release upgrades the index format, rem-graph status tells you and rem-graph sync rebuilds cleanly.",
        },
        {
          question: "Does RemGraph work completely air-gapped or offline?",
          answer:
            "Yes. Download the prebuilt archive and SHA256SUMS from GitHub Releases, or skip the model with REM_GRAPH_NO_MODEL=1. Once installed, RemGraph makes zero outbound network calls and zero LLM API calls.",
        },
        {
          question: "Why is rem-graph not on crates.io?",
          answer:
            "Releases are distributed via GitHub Releases with 6 prebuilt archives, SHA256SUMS, and signed GitHub workflow attestations — or built directly from Git with cargo install --locked --git.",
        },
        {
          question: "How do I uninstall cleanly?",
          answer:
            "Stop any detached HTTP server (rem-graph http list / stop), run rem-graph uninstall and rem-graph skill uninstall, remove project indexes with rem-graph uninit --force <project>, and delete the executable plus optional model directory.",
        },
      ],
    },
    cta: {
      eyebrow: "NEXT STEP",
      title: "Index a project in under two minutes",
      subtitle:
        "Walk through rem-graph init, node, explore, callers, and impact step by step in the Quick Start guide.",
      primaryLabel: "Open Quick Start →",
      secondaryLabel: "Connect Coding Agents (MCP)",
    },
  },

  zh: {
    hero: {
      eyebrow: "安装 REMGRAPH · MIT 开源",
      title: "单个 Rust 二进制，零云端配置。",
      subtitle:
        "在 Linux、macOS 或 Windows 上一键安装并自动校验 SHA-256。内置 SQLite/FTS5、38 种语言解析器、Layer-Lens 多工作树隔离与原生 MCP 服务，无需外部数据库或 API Key。",
      primaryCta: "查看快速上手",
      secondaryCta: "阅读完整安装文档",
    },
    stats: [
      { value: "6 个目标", label: "Linux、macOS 与 Windows 预编译包" },
      { value: "SHA-256", label: "强制比对发布版 SHA256SUMS" },
      { value: "32 MB", label: "可选离线模型 potion-code-16M-v2" },
      { value: "MIT 协议", label: "永久免费开源 · 零遥测上传" },
    ],
    tabs: {
      eyebrow: "选择平台",
      heading: "一条命令完成安装",
      tablistLabel: "按平台选择安装方式",
      copyLabel: "复制",
      copiedLabel: "已复制",
      copiedAnnouncement: "命令已复制到剪贴板",
      releasesLinkLabel: "前往 GitHub Releases →",
      archiveColumns: ["平台", "Target 三元组", "归档格式", "构建说明"],
      archiveRows: [
        {
          platform: "Linux x86_64",
          target: "x86_64-unknown-linux-musl",
          archive: ".tar.gz",
          notes: "musl 静态链接，无系统库依赖",
        },
        {
          platform: "Linux ARM64",
          target: "aarch64-unknown-linux-musl",
          archive: ".tar.gz",
          notes: "musl 静态链接，无系统库依赖",
        },
        {
          platform: "macOS Intel",
          target: "x86_64-apple-darwin",
          archive: ".tar.gz",
          notes: "附带 SHA256SUMS 与构建证明",
        },
        {
          platform: "macOS Apple Silicon",
          target: "aarch64-apple-darwin",
          archive: ".tar.gz",
          notes: "原生 M 系列芯片构建",
        },
        {
          platform: "Windows x86_64",
          target: "x86_64-pc-windows-msvc",
          archive: ".zip",
          notes: "原生 rem-graph.exe (MSVC)",
        },
        {
          platform: "Windows ARM64",
          target: "aarch64-pc-windows-msvc",
          archive: ".zip",
          notes: "原生 rem-graph.exe (ARM64)",
        },
      ],
      items: [
        {
          id: "unix",
          label: "Linux / macOS",
          lead: "自动识别平台归档，校验 SHA256SUMS 通过后才解压，并将 rem-graph 安装到 $HOME/.local/bin。",
          note: "依赖 curl 或 wget、tar 以及 sha256sum 或 shasum。可通过 REM_GRAPH_INSTALL_DIR 自定义目录；脚本不会修改你的 shell 配置文件。",
          commands: [
            { id: "unix-latest", title: "sh · 最新正式版", code: UNIX_CMD },
            { id: "unix-pin", title: "sh · 锁定指定版本", code: UNIX_PIN_CMD },
          ],
        },
        {
          id: "windows",
          label: "Windows (PowerShell)",
          lead: "适用于 PowerShell 5.1 及以上。同样校验 SHA-256，安装 rem-graph.exe 到 %LOCALAPPDATA%\\Programs\\rem-graph 并写入用户 PATH。",
          note: "安装后请重新打开终端使 PATH 生效。可用 REM_GRAPH_INSTALL_DIR 指定目录；在 Git Bash、MSYS2 或 Cygwin 中请改用 PowerShell 脚本。",
          commands: [
            { id: "win-latest", title: "powershell · 最新正式版", code: WIN_CMD },
            { id: "win-pin", title: "powershell · 锁定指定版本", code: WIN_PIN_CMD },
          ],
        },
        {
          id: "archives",
          label: "预编译包与 SHA-256 校验",
          lead: "每次 GitHub Release 提供 6 个平台的预编译压缩包、SHA256SUMS 校验清单以及 GitHub 构建出处证明（attestation）。",
          note: "Linux 构建采用 musl 静态链接，无需系统依赖库。解压后将 rem-graph 放入 PATH 即可运行。",
          showArchiveTable: true,
          commands: [
            { id: "archive-verify", title: "校验 SHA-256 与构建证明", code: VERIFY_ARCHIVE_CMD },
          ],
        },
        {
          id: "cargo",
          label: "Cargo 源码编译",
          lead: "只需 Rust 工具链和 C 编译器（内置 SQLite 与全部 tree-sitter 语法解析器均从源码编译）。",
          note: "包名为 rem-graph-rs，安装出的可执行文件名为 rem-graph。未发布到 crates.io，测试工具链版本锁定在 rust-toolchain.toml。",
          commands: [{ id: "cargo-install", title: "cargo · 从 Git 源码安装", code: CARGO_CMD }],
        },
      ],
    },
    model: {
      eyebrow: "可选 32 MB 离线语义模型",
      title: "minishlab/potion-code-16M-v2 — 校验后本机运行",
      description:
        "安装脚本默认额外下载约 32 MB、MIT 协议的静态词向量模型（锁定 revision），为自然语言 explore 与 semantic 查询提供纯 CPU 向量能力。",
      bullets: [
        "每个模型文件都必须通过脚本内置 SHA-256 校验，未全部通过前不会写入目录。",
        "默认存于 ${XDG_DATA_HOME:-$HOME/.local/share}/rem-graph/models/potion-code-16M-v2（Windows 为 %LOCALAPPDATA%\\rem-graph\\models\\potion-code-16M-v2），可用 REM_GRAPH_MODEL_PATH 修改。",
        "若本机目录或 Hugging Face 缓存已存在通过校验的副本，则自动跳过下载。",
        "完全可选：安装时加 REM_GRAPH_NO_MODEL=1，或运行时设 REM_GRAPH_SEMANTIC=0，仅用代码图谱 + BM25/FTS5。",
      ],
      ctaLabel: "了解 Terms 网关与混合检索",
      codeTitle: "可选模型开关",
      code: MODEL_OPT_CMD,
      note: "即使模型下载失败或跳过也不会中断安装，rem-graph 可正常运行；日后补装模型后会在下次 sync 自动补齐向量。",
    },
    verify: {
      eyebrow: "前两分钟",
      title: "验证安装、构建索引并接入编码助手",
      description: "三条本机命令，立刻为终端和 MCP 编码助手提供确定性代码上下文。",
      steps: [
        {
          tag: "步骤 01",
          title: "确认可执行文件",
          desc: "检查 rem-graph 已在 PATH 中并输出当前版本号。",
          cmdId: "step-version",
          cmd: "rem-graph --version",
        },
        {
          tag: "步骤 02",
          title: "索引当前仓库",
          desc: "创建 .rem-graph/（含独立 .gitignore）并在本机解析全部受支持源码。",
          cmdId: "step-init",
          cmd: "rem-graph init . && rem-graph status .",
        },
        {
          tag: "步骤 03",
          title: "一键配置 15+ MCP 助手",
          desc: "自动写入 Claude Code、Cursor、Codex CLI、OpenCode、Zed、Copilot 等配置，不改动其他 MCP 项。",
          cmdId: "step-mcp",
          cmd: "rem-graph install --yes && rem-graph skill install",
        },
      ],
    },
    faq: {
      eyebrow: "安装常见问题",
      title: "关于升级、离线与卸载",
      items: [
        {
          question: "如何升级到最新版本？",
          answer:
            "重新执行同一条安装脚本（或 cargo install 命令）即可覆盖更新，同样执行 SHA-256 校验并复用已验证的离线模型。若新版本升级索引结构，rem-graph status 会提示并通过 rem-graph sync 完成重建。",
        },
        {
          question: "支持完全离线或内网隔离环境吗？",
          answer:
            "完全支持。只需预先下载对应平台的预编译包和 SHA256SUMS，安装时可用 REM_GRAPH_NO_MODEL=1 跳过模型下载。运行期间零外网请求、零 LLM 调用。",
        },
        {
          question: "为什么没有发布在 crates.io 上？",
          answer:
            "正式版统一通过 GitHub Releases 分发 6 平台预编译包、SHA256SUMS 与工作流构建证明，也可使用 cargo install --locked --git 直接从 Git 仓库编译。",
        },
        {
          question: "如何彻底卸载 RemGraph？",
          answer:
            "先用 rem-graph http list/stop 停止后台 HTTP 服务，运行 rem-graph uninstall 与 rem-graph skill uninstall 移除助手配置，用 rem-graph uninit --force <project> 清理项目索引，最后删除可执行文件与可选模型目录。",
        },
      ],
    },
    cta: {
      eyebrow: "下一步",
      title: "两分钟跑通首个代码图谱索引",
      subtitle: "跟随快速上手教程，逐条实测 init、node、explore、callers 与 impact 的确定性输出。",
      primaryLabel: "进入快速上手 →",
      secondaryLabel: "配置 CLI 与 MCP 助手",
    },
  },

  vi: {
    hero: {
      eyebrow: "CÀI ĐẶT REMGRAPH · MÃ NGUỒN MỞ MIT",
      title: "Một binary Rust duy nhất. Không cần đám mây.",
      subtitle:
        "Cài đặt RemGraph có kiểm chứng SHA-256 tự động trên Linux, macOS hoặc Windows. Tích hợp sẵn SQLite/FTS5, 38 bộ phân tích ngôn ngữ, Layer-Lens tách nhánh đa worktree và máy chủ MCP gốc.",
      primaryCta: "Đi tới Bắt đầu nhanh",
      secondaryCta: "Đọc hướng dẫn cài đặt đầy đủ",
    },
    stats: [
      { value: "6 target", label: "Bản dựng sẵn cho Linux, macOS & Windows" },
      { value: "SHA-256", label: "Đối chiếu chặt với SHA256SUMS phát hành" },
      { value: "32 MB", label: "Mô hình ngoại tuyến tùy chọn potion-code-16M-v2" },
      { value: "MIT", label: "Miễn phí mã nguồn mở · không telemetry" },
    ],
    tabs: {
      eyebrow: "CHỌN HỆ ĐIỀU HÀNH",
      heading: "Cài RemGraph bằng một lệnh duy nhất",
      tablistLabel: "Các cách cài đặt theo nền tảng",
      copyLabel: "Sao chép",
      copiedLabel: "Đã chép",
      copiedAnnouncement: "Đã sao chép lệnh vào bộ nhớ tạm",
      releasesLinkLabel: "Xem tất cả GitHub Releases →",
      archiveColumns: ["Nền tảng", "Target Triple", "Định dạng", "Ghi chú bản dựng"],
      archiveRows: [
        {
          platform: "Linux x86_64",
          target: "x86_64-unknown-linux-musl",
          archive: ".tar.gz",
          notes: "Liên kết tĩnh musl, không cần thư viện hệ thống",
        },
        {
          platform: "Linux ARM64",
          target: "aarch64-unknown-linux-musl",
          archive: ".tar.gz",
          notes: "Liên kết tĩnh musl, không cần thư viện hệ thống",
        },
        {
          platform: "macOS Intel",
          target: "x86_64-apple-darwin",
          archive: ".tar.gz",
          notes: "Kèm SHA256SUMS & build attestation",
        },
        {
          platform: "macOS Apple Silicon",
          target: "aarch64-apple-darwin",
          archive: ".tar.gz",
          notes: "Bản dựng gốc Apple Silicon + SHA256SUMS",
        },
        {
          platform: "Windows x86_64",
          target: "x86_64-pc-windows-msvc",
          archive: ".zip",
          notes: "File thực thi rem-graph.exe (MSVC)",
        },
        {
          platform: "Windows ARM64",
          target: "aarch64-pc-windows-msvc",
          archive: ".zip",
          notes: "File thực thi rem-graph.exe (ARM64)",
        },
      ],
      items: [
        {
          id: "unix",
          label: "Linux / macOS",
          lead: "Tự chọn đúng gói cho máy bạn, bắt buộc khớp SHA-256 trong SHA256SUMS trước khi giải nén và cài rem-graph vào $HOME/.local/bin.",
          note: "Cần curl hoặc wget, tar và sha256sum hoặc shasum. Đặt REM_GRAPH_INSTALL_DIR để đổi thư mục cài; script không tự sửa shell profile của bạn.",
          commands: [
            { id: "unix-latest", title: "sh · bản phát hành mới nhất", code: UNIX_CMD },
            { id: "unix-pin", title: "sh · ghim phiên bản cố định", code: UNIX_PIN_CMD },
          ],
        },
        {
          id: "windows",
          label: "Windows (PowerShell)",
          lead: "Dành cho PowerShell 5.1 trở lên. Kiểm tra SHA-256 tương tự, cài rem-graph.exe vào %LOCALAPPDATA%\\Programs\\rem-graph và tự thêm vào user PATH.",
          note: "Mở terminal mới để PATH có hiệu lực. Dùng REM_GRAPH_INSTALL_DIR để đổi đường dẫn. Nếu dùng Git Bash, MSYS2 hoặc Cygwin, hãy chạy script PowerShell này.",
          commands: [
            { id: "win-latest", title: "powershell · bản phát hành mới nhất", code: WIN_CMD },
            { id: "win-pin", title: "powershell · ghim phiên bản cố định", code: WIN_PIN_CMD },
          ],
        },
        {
          id: "archives",
          label: "Gói dựng sẵn & SHA-256",
          lead: "Mỗi bản GitHub Release đi kèm 6 gói dựng sẵn cho từng nền tảng, tệp SHA256SUMS và chứng thực nguồn gốc dựng (build attestation).",
          note: "Các bản Linux được liên kết tĩnh bằng musl nên chạy độc lập không cần thư viện hệ thống. Giải nén và đưa rem-graph vào PATH.",
          showArchiveTable: true,
          commands: [
            {
              id: "archive-verify",
              title: "kiểm tra SHA-256 & build attestation",
              code: VERIFY_ARCHIVE_CMD,
            },
          ],
        },
        {
          id: "cargo",
          label: "Cargo (Từ mã nguồn)",
          lead: "Biên dịch trực tiếp từ kho Git khi có Rust toolchain và trình biên dịch C (SQLite và các grammar tree-sitter được biên dịch từ nguồn).",
          note: "Tên gói là rem-graph-rs; lệnh được cài là rem-graph. Gói không phát hành trên crates.io; phiên bản Rust được ghim trong rust-toolchain.toml.",
          commands: [{ id: "cargo-install", title: "cargo · biên dịch từ Git", code: CARGO_CMD }],
        },
      ],
    },
    model: {
      eyebrow: "MÔ HÌNH NGỮ NGHĨA NGOẠI TUYẾN 32 MB (TÙY CHỌN)",
      title: "minishlab/potion-code-16M-v2 — kiểm SHA-256, chạy thuần CPU",
      description:
        "Cả hai bộ cài tùy chọn tải thêm mô hình embedding tĩnh khoảng 32 MB (giấy phép MIT, ghim revision) để hỗ trợ truy vấn tự nhiên trong explore và semantic ngay trên máy.",
      bullets: [
        "Mọi tệp mô hình đều phải khớp mã SHA-256 nhúng trong script trước khi đặt vào thư mục đích.",
        "Lưu tại ${XDG_DATA_HOME:-$HOME/.local/share}/rem-graph/models/potion-code-16M-v2 (%LOCALAPPDATA%\\rem-graph\\models\\potion-code-16M-v2 trên Windows); đổi bằng REM_GRAPH_MODEL_PATH.",
        "Tự động bỏ qua tải nếu thư mục cục bộ hoặc Hugging Face cache đã có bản hợp lệ.",
        "Hoàn toàn tùy chọn: truyền REM_GRAPH_NO_MODEL=1 khi cài hoặc đặt REM_GRAPH_SEMANTIC=0 để chạy thuần đồ thị + BM25/FTS5.",
      ],
      ctaLabel: "Xem Terms Gate & Tìm kiếm lai",
      codeTitle: "tùy chọn mô hình ngoại tuyến",
      code: MODEL_OPT_CMD,
      note: "Nếu bỏ qua hoặc tải mô hình lỗi, quá trình cài vẫn hoàn tất bình thường — RemGraph hoạt động mượt mà bằng đồ thị + BM25 và sẽ tự nhúng vector ở lần sync tiếp theo nếu bạn cài thêm sau.",
    },
    verify: {
      eyebrow: "HAI PHÚT ĐẦU TIÊN",
      title: "Kiểm tra, lập index và kết nối coding agent",
      description:
        "Ba lệnh chạy trên máy đưa bạn từ bản cài mới tới ngữ cảnh đồ thị mã xác định cho terminal và MCP.",
      steps: [
        {
          tag: "BƯỚC 01",
          title: "Xác nhận binary",
          desc: "Đảm bảo rem-graph đã nằm trong PATH và in đúng phiên bản vừa cài.",
          cmdId: "step-version",
          cmd: "rem-graph --version",
        },
        {
          tag: "BƯỚC 02",
          title: "Lập index kho mã",
          desc: "Tạo .rem-graph/ (có sẵn .gitignore riêng) và phân tích cục bộ toàn bộ tệp nguồn được hỗ trợ.",
          cmdId: "step-init",
          cmd: "rem-graph init . && rem-graph status .",
        },
        {
          tag: "BƯỚC 03",
          title: "Cấu hình 15+ agent MCP",
          desc: "Tự động thêm rem-graph vào Claude Code, Cursor, Codex CLI, OpenCode, Zed, Copilot mà không đụng các MCP khác.",
          cmdId: "step-mcp",
          cmd: "rem-graph install --yes && rem-graph skill install",
        },
      ],
    },
    faq: {
      eyebrow: "CÂU HỎI THƯỜNG GẶP",
      title: "Cập nhật, chạy ngoại tuyến và gỡ cài đặt",
      items: [
        {
          question: "Cập nhật RemGraph lên bản mới như thế nào?",
          answer:
            "Chạy lại đúng script cài đặt (hoặc lệnh cargo install). Script ghi đè binary mới với đầy đủ kiểm tra SHA-256 và giữ lại mô hình ngoại tuyến hợp lệ. Nếu bản mới đổi định dạng index, rem-graph status sẽ báo và rem-graph sync tự xây dựng lại.",
        },
        {
          question: "RemGraph có chạy được trong môi trường air-gapped hoàn toàn không?",
          answer:
            "Có. Tải gói dựng sẵn cùng SHA256SUMS từ GitHub Releases hoặc bỏ qua mô hình với REM_GRAPH_NO_MODEL=1. Sau khi cài, RemGraph không gửi bất kỳ lưu lượng mạng hay lời gọi LLM nào ra ngoài.",
        },
        {
          question: "Tại sao rem-graph không có trên crates.io?",
          answer:
            "Các bản phát hành được phân phối qua GitHub Releases với 6 gói dựng sẵn, tệp SHA256SUMS và build attestation đã ký — hoặc biên dịch trực tiếp từ Git bằng cargo install --locked --git.",
        },
        {
          question: "Làm sao để gỡ cài đặt sạch sẽ?",
          answer:
            "Dừng các HTTP server chạy nền (rem-graph http list / stop), chạy rem-graph uninstall và rem-graph skill uninstall, xóa index từng dự án bằng rem-graph uninit --force <project>, rồi xóa tệp thực thi cùng thư mục mô hình nếu có.",
        },
      ],
    },
    cta: {
      eyebrow: "BƯỚC TIẾP THEO",
      title: "Lập index dự án đầu tiên trong dưới hai phút",
      subtitle:
        "Thực hành từng lệnh rem-graph init, node, explore, callers và impact trong hướng dẫn Bắt đầu nhanh.",
      primaryLabel: "Mở hướng dẫn Bắt đầu nhanh →",
      secondaryLabel: "Xem CLI & Công cụ MCP",
    },
  },
};
