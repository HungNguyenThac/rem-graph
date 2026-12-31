<div align="center">

<a href="#vì-sao-chọn-remgraph">
  <img src="../site/public/rem-graph-logo.svg" width="56" height="56" alt="RemGraph" />
</a>

# RemGraph

**Code graph engine cục bộ cho AI coding agent và lập trình viên.**

_Cắt giảm 61% chi phí API token và giữ context gọn sạch. Chạy 100% cục bộ không rò rỉ bất kỳ dữ liệu nào ra ngoài, dựa trên đồ thị gọi hàm xác định, từ vựng đội ngũ và luồng nghiệp vụ đã kiểm chứng._<br />
_Một binary Rust duy nhất: truy vấn mili giây, Layer-Lens tách nhánh worktree, tìm kiếm ngữ nghĩa offline, Guard Hooks giữ agent đi trên graph và Viewer UI ngay trên máy._

<p>
  <a href="https://remgraph.xyz/vi/"><img src="https://img.shields.io/badge/website-remgraph.xyz-047857?style=flat-square" alt="Website: remgraph.xyz" /></a>
  <a href="https://github.com/HungNguyenThac/rem-graph/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/HungNguyenThac/rem-graph/ci.yml?branch=main&style=flat-square&label=CI&color=047857" alt="CI" /></a>
  <a href="https://github.com/HungNguyenThac/rem-graph/releases"><img src="https://img.shields.io/github/v/release/HungNguyenThac/rem-graph?style=flat-square&color=0f766e" alt="Release" /></a>
  <a href="https://codecov.io/gh/HungNguyenThac/rem-graph"><img src="https://img.shields.io/codecov/c/github/HungNguyenThac/rem-graph/main?style=flat-square&color=047857" alt="Codecov" /></a>
  <a href="https://remgraph.xyz/docs/reference/languages"><img src="https://img.shields.io/badge/languages-38%20IDs-0f766e?style=flat-square" alt="38 Language IDs" /></a>
  <a href="https://remgraph.xyz/docs/reference/mcp"><img src="https://img.shields.io/badge/MCP-15%2B%20agents-047857?style=flat-square" alt="15+ MCP Agents" /></a>
  <a href="../../LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT-334155?style=flat-square" alt="MIT License" /></a>
</p>

<p>
  <a href="../../README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <strong>Tiếng Việt</strong> · <a href="https://remgraph.xyz/vi/docs/">remgraph.xyz/vi/docs</a>
</p>

<p>
  <a href="#vì-sao-chọn-remgraph">Vì sao chọn RemGraph</a> ·
  <a href="#ứng-dụng-thực-tế">Ứng dụng</a> ·
  <a href="#cài-đặt">Cài đặt</a> ·
  <a href="#bắt-đầu-nhanh">Bắt đầu nhanh</a> ·
  <a href="#mcp">MCP</a> ·
  <a href="#agents-và-ide">Agents &amp; IDE</a> ·
  <a href="#benchmarks">Benchmarks</a> ·
  <a href="#layer-lens-một-index-dùng-chung-cho-mọi-git-worktree">Layer-Lens</a> ·
  <a href="#terms-ánh-xạ-ngôn-ngữ-đội-ngũ-sang-symbol-trong-code">Terms</a> ·
  <a href="#flows-giữ-thay-đổi-đi-đúng-luồng-nghiệp-vụ-thật">Flows</a> ·
  <a href="#agent-guard-hooks-giữ-coding-agent-đi-trên-graph">Guard Hooks</a> ·
  <a href="#remgraph-viewer-ui-soi-codebase-ngay-trên-máy">Viewer UI</a> ·
  <a href="#tài-liệu">Tài liệu</a>
</p>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-overview-dark.svg" />
  <img src="../site/public/rem-graph-overview-light.svg" width="960" alt="Kiến trúc RemGraph: mã nguồn và tri thức miền đi vào một binary Rust native duy nhất với MVCC SQLite/FTS5, Layer-Lens, embedding offline và shared daemon, phục vụ MCP, CLI, Guard Hooks và RemGraph Viewer UI." />
</picture>

</div>

<br />

> [!TIP]
> **Index một lần. Cô lập từng branch. Soi rõ từng flow.**
> Chạy một shared daemon trên `main` và gắn các layer `git worktree` cô lập trong 8.1 s / 3.0 MiB
> mỗi nhánh. Trong bài đo Harbor 0.28.0 trên 12 bài toán (`sculta` 95.7K LOC Rust +
> `enterprise-private` 2.49M LOC TS), RemGraph giảm **52.6%** token trên Hydrogen High và **61.2%**
> trên Neon Medium với tỉ lệ đạt **12/12** ở cả 2 model — không gọi LLM, không cần API key và không
> gửi dòng code nào ra khỏi máy.

---

## Vì sao chọn RemGraph <a href="https://remgraph.xyz/vi/engine"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/engine%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Khám phá Engine trên remgraph.xyz" /></a>

Coding agent thường đốt context window vào những vòng lặp `rg` quét rộng trên repo lớn. Chúng không
hiểu từ vựng nghiệp vụ của đội ngũ, mất dấu ngay khi code đi qua event bất đồng bộ hoặc hàng đợi, và
ngốn hàng gigabyte RAM mỗi khi nhiều phiên `git worktree` song song nhân bản cùng một index.

RemGraph thay tìm kiếm text rời rạc bằng một đồ thị mã nguồn cục bộ bền vững. Symbol được lưu thành
node ổn định theo byte; lời gọi hàm, import, kế thừa và kiểu dữ liệu trở thành các cạnh đã phân
giải. Toàn bộ nằm gọn trong một binary Rust duy nhất có sẵn SQLite, 38 bộ trích xuất ngôn ngữ và
template, mô hình embedding offline tuỳ chọn 32 MB, cùng MCP stdio/HTTP cho hơn 15 coding agent.

| Năng lực                                                                   | Vấn đề giải quyết                                    | Kết quả đo kiểm                                                                                       |
| :------------------------------------------------------------------------- | :--------------------------------------------------- | :---------------------------------------------------------------------------------------------------- |
| **Core Graph Engine**                                                      | Quét `rg` mù quáng và đổ cả file dài vào context     | **−61.2% / −52.6%** API token (12/12 pass); **1.00 / 1.00** Recall@10; **2.15 s** sync trên 2.49M LOC |
| [**Layer-Lens**](#layer-lens-một-index-dùng-chung-cho-mọi-git-worktree)    | Worktree song song nhân bản index hàng gigabyte      | **8.1 s · 3.0 MiB** mỗi nhánh con (nhỏ hơn **980×** trên monorepo 39k file)                           |
| [**Terms**](#terms-ánh-xạ-ngôn-ngữ-đội-ngũ-sang-symbol-trong-code)         | Spec dùng thuật ngữ sản phẩm, không dùng tên symbol  | Tỉ lệ khớp `explore` tăng **17.3% → 96.4%** (0% lệch trên tập đối chứng)                              |
| [**Business Flows**](#flows-giữ-thay-đổi-đi-đúng-luồng-nghiệp-vụ-thật)     | Call graph tĩnh dừng ở event, queue, UI và bài test  | **55 / 55** luồng production khớp sạch trên monorepo 39k file + cổng kiểm tra CI                      |
| [**Agent Guard Hooks**](#agent-guard-hooks-giữ-coding-agent-đi-trên-graph) | Agent hay quay lại `grep` và đọc file cả nghìn dòng  | 3 hook cấp dự án trên 4 client (giới hạn đọc 250 dòng / 25K ký tự)                                    |
| [**RemGraph Viewer UI**](#remgraph-viewer-ui-soi-codebase-ngay-trên-máy)   | Cây gọi hàm sâu rất khó theo dõi bằng text terminal  | Trình xem web 10 góc nhìn nhúng sẵn trên `127.0.0.1`, xuất SVG/PNG                                    |
| [**Shared daemon**](#shared-daemon-tối-ưu-cho-laptop-chạy-đa-agent)        | Nhiều IDE và agent tranh chấp lock SQLite và tốn RAM | **70–525 MiB** RAM sync tăng dần (monorepo 39k file), dự phòng không gián đoạn                        |

---

## Ứng dụng thực tế <a href="https://remgraph.xyz/vi/use-cases"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/use-cases%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Khám phá Ứng dụng trên remgraph.xyz" /></a>

Vì RemGraph xây dựng đồ thị mã nguồn bền vững kết hợp cùng `terms`, `flows` và `layer-lens`, công cụ
này tham gia được vào nhiều quy trình kỹ thuật chứ không chỉ tìm kiếm code. Ở mọi kịch bản dưới đây,
agent đọc đúng symbol và chuỗi gọi đã kiểm chứng thay vì đoán mò từ log grep dài: tiết kiệm token và
chi phí API, giữ context gọn sạch, chạy 100% cục bộ không rò rỉ bất kỳ dữ liệu nào ra ngoài, rút
ngắn thời gian phát triển và giảm tải RAM/CPU trên máy.

| Ứng dụng                                     | Cách RemGraph tham gia                                                                                                                                                                                             | Lệnh & góc nhìn dùng                                        |
| :------------------------------------------- | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | :---------------------------------------------------------- |
| **Coding với AI gọn context, không rò data** | Đưa vào model khung cấu trúc gọn, caller chính xác và flow đã kiểm chứng thay vì đổ file nghìn dòng. Giảm tới 61.2% API token (đạt 12/12 trên cả 2 model), tối ưu chi phí và chạy 100% cục bộ không rò rỉ dữ liệu. | `rem_graph_explore`, `node`, `callers`, Guard Hooks         |
| **Knowledge base theo từng feature**         | Phát hiện chính xác feature hoặc flow nào bị thay đổi trên commit/PR, rồi chỉ kích hoạt làm mới tài liệu cho đúng phạm vi đó thay vì dựng lại toàn bộ repo.                                                        | `flows touched`, `impact`, `explore`                        |
| **Review local & review PR nhanh, gọn**      | Kiểm tra phạm vi ảnh hưởng, caller trực tiếp và các luồng nghiệp vụ liên quan trong vài mili giây ngay trên máy hoặc trong CI — nhanh, tiết kiệm và an toàn hơn để LLM tự đoán diff.                               | `callers`, `impact`, `flows touched --base origin/main`     |
| **Thay thế công cụ agent memory**            | Lưu từ vựng đội ngũ trong `terms` và luồng nghiệp vụ trong `flows` để agent nắm ngay hành vi hệ thống từ lượt đầu, gắn chặt vào code thật thay vì bộ nhớ vector dễ lệch.                                           | `terms`, `flows`, `flows check`, `rem_graph_explore`        |
| **Dọn dẹp dead code an toàn**                | Rà soát các symbol không được tham chiếu với bộ lọc loại trừ tường minh và kiểm tra lại caller trước khi xoá mã cũ.                                                                                                | RemGraph Viewer UI (`#/dead-code`), `callers`, `impact`     |
| **Di trú ngôn ngữ & chuyển sang Rust**       | Chuyển repo JS, Python hay Electron sang Rust hoặc ứng dụng native? Dựa vào 38 bộ phân tích ngôn ngữ, Architecture Map và `flows` để bám sát mọi điểm vào và ranh giới nghiệp vụ.                                  | `#/architecture`, `#/flow`, `flows`, 38 language extractors |
| **Phát triển song song nhiều agent**         | Chạy đồng thời các agent code, review và tài liệu trên các layer `git worktree` cô lập (`8.1 s · 3.0 MiB` mỗi nhánh) dùng chung một daemon, không tốn hàng GB RAM nhân bản index.                                  | `init --parent`, `layers`, shared daemon                    |

> [!TIP]
> **Dùng Business Flows như bộ nhớ xác định cho agent (và hướng mở rộng sắp tới):**
> Nhiều đội ngũ cài thêm công cụ agent memory ngoài nhưng sớm gặp tình trạng ghi chú lỗi thời, không
> kiểm chứng được. Vì `flows` của RemGraph nằm trong Git và được kiểm tra tự động theo symbol thật
> qua CI (`rem-graph flows check`), chúng đóng vai trò bộ nhớ nghiệp vụ tin cậy ngay lập tức.
> **Sắp tới:** mở rộng `flows` để trỏ trực tiếp tới `plan.md` và tài liệu thiết kế, giúp agent vừa
> hiểu luồng code chạy thật vừa tham chiếu được các quyết định nghiệp vụ phía sau.

---

## Cài đặt <a href="https://remgraph.xyz/vi/download"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/download%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Tải RemGraph trên remgraph.xyz" /></a>

### Trình cài đặt bản phát hành (khuyên dùng)

Tải gói build sẵn cho hệ điều hành hiện tại, xác thực checksum SHA-256 theo `SHA256SUMS` và cài
binary `rem-graph`:

```sh
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

```powershell
# Windows PowerShell 5.1+
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

Trình cài đặt cũng tải bảng embedding tĩnh tuỳ chọn `potion-code-16M-v2` (32 MB, ghim sẵn revision
và SHA-256) phục vụ tìm kiếm ngữ nghĩa offline trên CPU. Đặt `REM_GRAPH_NO_MODEL=1` để bỏ qua hoặc
`REM_GRAPH_MODEL_PATH` để trỏ tới thư mục riêng
([chi tiết](https://remgraph.xyz/vi/docs/guide/install#the-semantic-search-model)).

**Gói thêm tuỳ chọn:** chạy lại trình cài đặt với `REM_GRAPH_BLINK=1` để tải thêm model
`blink-code-16M` (64 MB). Khi đó rem-graph dùng nó thay cho potion; chạy `rem-graph index` ở các dự án
đã index, và xoá thư mục model của nó để quay lại.

### Build từ mã nguồn

SQLite đã được đóng gói sẵn, không cần cài header SQLite của hệ thống:

```bash
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
# hoặc từ thư mục mã nguồn cục bộ:
cargo install --locked --path crates/rem-graph-cli
```

<details>
<summary>Ghim phiên bản, gói build sẵn &amp; xác thực provenance</summary>

Ghim đúng một tag phát hành:

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.sh \
  | REM_GRAPH_VERSION=vX.Y.Z sh
```

```powershell
$env:REM_GRAPH_VERSION = "vX.Y.Z"
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.ps1 | iex
```

Gói build sẵn phát hành trên GitHub Releases (Linux musl tĩnh liên kết `mimalloc`; bản native cho
macOS và Windows):

| Nền tảng            | Target                       | Gói nén   |
| :------------------ | :--------------------------- | :-------- |
| Linux x86_64        | `x86_64-unknown-linux-musl`  | `.tar.gz` |
| Linux ARM64         | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS Intel         | `x86_64-apple-darwin`        | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin`       | `.tar.gz` |
| Windows x86_64      | `x86_64-pc-windows-msvc`     | `.zip`    |
| Windows ARM64       | `aarch64-pc-windows-msvc`    | `.zip`    |

Xác thực provenance build bằng GitHub CLI:

```bash
gh attestation verify rem-graph-X.Y.Z-x86_64-unknown-linux-musl.tar.gz \
  --repo HungNguyenThac/rem-graph \
  --signer-workflow HungNguyenThac/rem-graph/.github/workflows/release.yml \
  --deny-self-hosted-runners
```

</details>

---

## Bắt đầu nhanh <a href="https://remgraph.xyz/vi/docs/guide/quick-start"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/guide/quick-start%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Đọc hướng dẫn Bắt đầu nhanh trên remgraph.xyz" /></a>

Lập chỉ mục kho mã và chạy các truy vấn đầu tiên trong chưa tới 2 phút:

```bash
cd /path/to/project
rem-graph init .                                        # tạo index (files, nodes, edges)
rem-graph status .                                      # kiểm tra trạng thái (-v / --json để xem thống kê)
rem-graph search "main" -p .                            # tìm symbol khớp chính xác kèm file và dòng
rem-graph explore "startup and configuration flow" -p . # mã nguồn gốc + chuỗi gọi hàm + business flow
REM_GRAPH_UI=1 rem-graph ui                             # mở RemGraph Viewer UI trên 127.0.0.1:4747
```

Chọn lệnh phù hợp với thông tin bạn đang có:

| Bạn đang biết gì                          | Lệnh dùng                                             |
| :---------------------------------------- | :---------------------------------------------------- |
| Tên symbol chính xác                      | `search`, `node`, `callers`, `callees`, `impact`      |
| Hành vi cần tìm, chưa biết tên hàm        | `semantic`, rồi đưa symbol trả về vào các lệnh đồ thị |
| "Tính năng X chạy thế nào" qua nhiều file | `explore` kèm một câu ngắn hoặc 2–4 định danh         |
| Luồng nghiệp vụ đã khai báo               | `flows list` · `flows show <id>` · `flows touched`    |
| Soi chuỗi gọi hàm & sơ đồ module          | `REM_GRAPH_UI=1 rem-graph ui`                         |

Danh sách đầy đủ lệnh con: [CLI Reference](https://remgraph.xyz/docs/reference/cli).

---

## MCP <a href="https://remgraph.xyz/docs/reference/mcp"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/mcp%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Xem MCP Reference trên remgraph.xyz" /></a>

RemGraph tích hợp sẵn MCP server qua stdio và HTTP cho hơn 15 coding agent. Đăng ký thủ công trong
bất kỳ MCP client nào:

```json
{
  "mcpServers": {
    "rem-graph": {
      "command": "rem-graph",
      "args": ["serve", "--mcp"]
    }
  }
}
```

Hoặc in đúng đoạn cấu hình cho từng client mà không ghi ra file bằng
`rem-graph install --print-config <client>` (ví dụ `cursor`, `copilot-cli`, `jetbrains`).

- **Định tuyến đa dự án:** tự xác định kho mã qua `projectPath`, client roots hoặc workspace
  adoption trên một shared daemon cho mỗi dự án.
- **Giao thức và bộ tool:** đàm phán phiên bản MCP từ `2024-11-05` đến `2026-07-28` không trạng
  thái. Tùy chỉnh các tool phơi bày bằng biến `REM_GRAPH_MCP_TOOLS`
  ([MCP Reference](https://remgraph.xyz/docs/reference/mcp)).
- **Client chỉ hỗ trợ MCP global:** GitHub Copilot CLI, JetBrains IDEs, Hermes Agent và registry MCP
  của Antigravity (`~/.gemini/config/mcp_config.json`) chỉ đọc file ở thư mục người dùng, nên hãy
  cấu hình bằng đoạn JSON phía trên.

---

## Agents và IDE <a href="https://remgraph.xyz/vi/docs/guide/agents"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/guide/agents%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Đọc hướng dẫn Agents & IDE trên remgraph.xyz" /></a>

Gắn RemGraph vào kho mã cho các coding agent và tạo index chỉ bằng một lệnh:

```bash
rem-graph install --target=auto --yes --init
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init
rem-graph init --target=kiro .
rem-graph init --target=zed .
```

`rem-graph install`, `rem-graph uninstall` và `rem-graph skill` **chỉ hoạt động ở mức project-local**.
Lệnh từ chối `--global` và bỏ qua các biến đường dẫn cấp user (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`),
nên cấu hình toàn máy của bạn không bao giờ bị sửa ngoài ý muốn.

- **MCP cấp workspace & hướng dẫn gốc gọn nhẹ:** ghi file MCP cấp dự án và khối hướng dẫn gốc
  (`AGENTS.md` / `CLAUDE.md`) cho Claude Code, Cursor / Grok Build, Codex CLI, OpenCode, Gemini
  CLI, Kiro, Zed, VS Code, Trae, Qoder và Zuno. Cấu hình Claude đặt sẵn `"alwaysLoad": true` để
  tool sẵn sàng ngay từ prompt đầu tiên. Sổ tay authoring/khôi phục `SKILL.md` là tuỳ chọn qua
  `--with-skill` (hoặc `rem-graph skill install`).
- **Guard Hooks cấp dự án (4 client):** cài mặc định cho Claude Code (`.claude/`), Antigravity
  (`.agents/`), Codex (`.codex/`) và Cursor / Grok Build (`.cursor/`). Thêm `--no-hooks` để bỏ qua
  hook, hoặc gỡ sạch bằng `rem-graph uninstall --target=auto --yes`.

<details>
<summary>Quy trình cài đặt cho AI agent, plugin Claude Code &amp; sổ tay thao tác</summary>

#### Quy trình cài đặt từng bước

1. Kiểm tra `rem-graph --version` (và `node --version` để chạy Guard Hooks). Cài binary nếu chưa có.
2. Chạy `rem-graph install --target=auto --yes --init` tại thư mục gốc dự án.
3. Xác nhận:
   - `rem-graph status .` in `OK (...)` (read guard và search guard tự kích hoạt khi đã có
     `.rem-graph/rem-graph.db` hoặc `.rem-graph/layer.json`).
   - `rem-graph skill status` in `up to date` (nếu bạn đã bật tuỳ chọn `--with-skill`).
   - File hook có mặt ở `.claude/settings.json`, `.agents/hooks.json`, `.codex/hooks.json` hoặc
     `.cursor/hooks.json`.
   - `AGENTS.md` và `CLAUDE.md` chứa khối `<!-- REM_GRAPH_START -->` ... `<!-- REM_GRAPH_END -->`.
4. Kích hoạt riêng theo client:
   - **Codex:** đánh dấu trust cho dự án rồi chạy `/hooks` bên trong Codex để duyệt
     `.codex/hooks.json`.
   - **Antigravity:** thêm `rem-graph` (`command: "rem-graph"`, `args: ["serve", "--mcp"]`, không
     thêm trường `type`) một lần vào `~/.gemini/config/mcp_config.json`. File `.agents/hooks.json`
     trong dự án đã được cài sẵn (thêm `--with-skill` nếu cần cài thêm `.agents/skills/rem-graph/SKILL.md`).
   - **Mọi client:** khởi động lại IDE hoặc agent để nạp MCP server và hooks mới.

#### Plugin Claude Code (tuỳ chọn)

```text
/plugin marketplace add HungNguyenThac/rem-graph
/plugin install large-read-guard@rem-graph-tools
/reload-plugins
```

#### Quản lý agent skill nhúng sẵn sau khi nâng cấp

```bash
rem-graph skill install --yes
rem-graph skill status
rem-graph skill update --dry-run --diff
```

#### Sổ tay ngắn gọn cho coding agent

1. Chạy `rem-graph status <project>` trước khi tìm hiểu (chỉ thêm `-v` hoặc `--json` khi cần thống
   kê chi tiết).
2. Đi từ hẹp đến rộng: `rem_graph_node` đọc symbol đã biết kèm chuỗi gọi, `rem_graph_search` tìm tên
   gần đúng, `rem_graph_semantic` tìm khi chưa biết tên.
3. Dùng `rem_graph_explore` cho câu hỏi kiến trúc, chuỗi gọi hoặc luồng nhiều file (`mode: "skeleton"`
   để định vị trước).
4. Chạy `rem_graph_impact` trước khi sửa bất kỳ symbol dùng chung nào.
5. Khi kết quả mở đầu bằng `Flows this question names`, hãy mở rộng đúng các bước đó thay vì viết
   nhánh song song.
6. Khi cụm từ của đội ngũ chưa khớp và bạn tìm ra symbol thật, bổ sung ngay vào
   `.rem-graph/terms.json`.
7. Tin vào index cấu trúc; chỉ đọc lại các file được báo đã cũ.
8. Dùng `rem-graph sync <project>` để cập nhật tăng dần; chỉ chạy lại `index` toàn phần khi thật sự
   cần.

</details>

Hướng dẫn: [Agents & IDEs](https://remgraph.xyz/vi/docs/guide/agents) ·
[MCP Reference](https://remgraph.xyz/docs/reference/mcp) ·
[`editors/zed/README.md`](../../editors/zed/README.md).

---

## Benchmarks <a href="https://remgraph.xyz/vi/benchmarks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/benchmarks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Xem Benchmark tương tác trên remgraph.xyz" /></a>

**Tiết kiệm tới 61.2% token so với `no-mcp`, đạt tỉ lệ pass 12/12 trên cả 2 model.**
Đo bằng **Harbor 0.28.0** qua 12 bài toán tất định trên `sculta` (95.7K LOC Rust) và
`enterprise-private` (monorepo 2.49M LOC TS/NestJS/React), đối chiếu **RemGraph** với
`no-mcp` (mốc chuẩn 0%), [codebase-memory-mcp 0.13.0](https://github.com/DeusData/codebase-memory-mcp) (`CBM`),
[oraios/serena 2.1.0](https://github.com/oraios/serena),
[colbymchenry/codegraph 1.6.7](https://github.com/colbymchenry/codegraph) và
[GitNexus 1.6.12](https://github.com/abhigyanpatwari/GitNexus) (kiểm toán chống rò rỉ `0/120`).

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-benchmarks-dark.svg" />
  <img src="../site/public/rem-graph-benchmarks-light.svg" width="960" alt="Benchmark Harbor 0.28.0: RemGraph tiết kiệm 52.6% token trên Gemini 4 Hydrogen High và 61.2% trên Gemini 4 Neon Medium với tỉ lệ pass 12/12, Recall@10 1.00/1.00, 0.00% drift, incremental sync 2.15 s và Peak RAM 1.31 GB trên 2.49M LOC." />
</picture>
</div>

<br />

### Ma trận đối chiếu đầy đủ 6 arm

> **Chú thích:** `✅` Tốt nhất / chi phí thấp nhất trong hàng · `🔺` Chi phí cao nhất / chậm nhất / trượt trong hàng · `%` của agent biểu diễn mức chênh lệch so với `no-mcp` (`0.0%` mốc chuẩn; số âm = tiết kiệm).

| Chỉ số                                                        | [![RemGraph](https://img.shields.io/badge/RemGraph-047857?style=flat-square)](https://remgraph.xyz/vi/benchmarks) |      `no-mcp` (mốc 0%)      |         CBM `0.13.0`          |         Serena `2.1.0`          |        CodeGraph `1.6.7`        |        GitNexus `1.6.12`         |
| :------------------------------------------------------------ | :---------------------------------------------------------------------------------------------------------------: | :-------------------------: | :---------------------------: | :-----------------------------: | :-----------------------------: | :------------------------------: |
| **Hydrogen High · 12 Bài toán** _(Pass · % · Token)_          |                                          ✅ **12/12 · −52.6%** _(4.05M)_                                          |   12/12 · 0.0% _(8.55M)_    |   12/12 · −14.9% _(7.27M)_    |     12/12 · −6.0% _(8.03M)_     |     12/12 · +7.0% _(9.15M)_     |   🔺 12/12 · +20.5% _(10.30M)_   |
| &nbsp;&nbsp;↳ `sculta` _(6 bài Rust · Lượt · Wall)_           |                                        ✅ **6/6 · −40.6%** · 9.8T · 226.8s                                        | 6/6 · 0.0% · 10.8T · 265.6s | 6/6 · +10.8% · 12.7T · 379.5s |  6/6 · +23.3% · 12.8T · 492.8s  |  6/6 · +40.6% · 13.0T · 449.1s  | 🔺 6/6 · +48.1% · 14.3T · 393.9s |
| &nbsp;&nbsp;↳ `enterprise-private` _(6 bài TS · Lượt · Wall)_ |                                       ✅ **6/6 · −58.9%** · 11.2T · 248.1s                                        | 6/6 · 0.0% · 17.7T · 470.0s | 6/6 · −28.5% · 14.0T · 418.2s |  6/6 · −21.5% · 14.0T · 520.7s  |  6/6 · −10.8% · 13.8T · 360.9s  | 🔺 6/6 · +5.8% · 15.2T · 401.8s  |
| **Neon Medium · 12 Bài toán** _(Pass · % · Token)_            |                                          ✅ **12/12 · −61.2%** _(0.92M)_                                          |   12/12 · 0.0% _(2.37M)_    |   12/12 · +30.9% _(3.11M)_    |   🔺 11/12 · +29.4% _(3.07M)_   |   🔺 11/12 · +13.4% _(2.69M)_   |   🔺 12/12 · +66.4% _(3.95M)_    |
| &nbsp;&nbsp;↳ `sculta` _(6 bài Rust · Lượt · Wall)_           |                                        ✅ **6/6 · −63.1%** · 6.5T · 310.0s                                        | 6/6 · 0.0% · 6.2T · 237.3s  | 6/6 · +27.8% · 9.5T · 385.9s  |  6/6 · +10.3% · 9.2T · 387.6s   |   6/6 · +0.6% · 7.8T · 318.7s   | 🔺 6/6 · +76.9% · 10.0T · 461.4s |
| &nbsp;&nbsp;↳ `enterprise-private` _(6 bài TS · Lượt · Wall)_ |                                        ✅ **6/6 · −59.2%** · 5.7T · 237.7s                                        | 6/6 · 0.0% · 7.7T · 290.5s  | 6/6 · +34.3% · 8.2T · 341.5s  | 🔺 5/6 · +49.8% · 9.2T · 422.5s | 🔺 5/6 · +27.1% · 7.5T · 290.8s | 🔺 6/6 · +55.2% · 8.8T · 337.1s  |
| **Trụ cột 2 · `sculta` Edge F1** _(P / R)_                    |                                            ✅ **0.97** _(1.00 / 0.95)_                                            |              —              |    ✅ 0.97 _(1.00 / 0.95)_    |      0.92 _(0.94 / 0.89)_       |     ✅ 0.97 _(0.95 / 1.00)_     |     🔺 0.67 _(0.95 / 0.51)_      |
| **Trụ cột 2 · `enterprise` Edge F1** _(P / R)_                |                                            ✅ **0.89** _(0.85 / 0.94)_                                            |              —              |     0.69 _(0.74 / 0.65)_      |     🔺 0.65 _(0.81 / 0.55)_     |     ✅ 0.89 _(0.85 / 0.94)_     |       0.80 _(0.69 / 0.94)_       |
| **Trụ cột 2 · Truy xuất Recall@10** _(sculta / ent)_          |                                      ✅ **1.00 / 1.00** _(R@5: 0.95 / 0.85)_                                      |         0.83 / 0.47         |        🔺 0.48 / 0.00         |           0.75 / 0.23           |           0.80 / 0.77           |          🔺 0.75 / 0.00          |
| **Trụ cột 2 · Post-Edit Drift %** _(sculta / ent)_            |                                               ✅ **0.00% / 0.00%**                                                |              —              |       ✅ 0.00% / 0.00%        |          33.3% / 0.00%          |        🔺 33.3% / 33.3%         |          33.3% / 0.00%           |
| **Trụ cột 1 · Cold Index** _(sculta / ent)_                   |                                                 3.88 s / 149.6 s                                                  |             N/A             |    ✅ **3.59 s / 48.15 s**    |        14.58 s / 202.8 s        |        4.46 s / 115.6 s         |       🔺 253.3 s / 295.3 s       |
| **Trụ cột 1 · Incremental Sync** _(sculta / ent)_             |                                              ✅ **371 ms / 2.15 s**                                               |             N/A             |       3.26 s / 53.16 s        |        1.88 s / 45.65 s         |        890 ms / 28.97 s         |      🔺 53.23 s / 243.76 s       |
| **Trụ cột 1 · Peak RAM / RSS** _(sculta / ent)_               |                                             ✅ **301.6 MB / 1.31 GB**                                             |             N/A             |      235.1 MB / 2.81 GB       |       271.4 MB / 6.10 GB        |       807.3 MB / 5.05 GB        |       🔺 1.74 GB / 6.25 GB       |
| **Trụ cột 1 · Chi phí MCP Schema** _(`o200k`)_                |                                           ✅ **1,556 tok** _(6 tools)_                                            |      0 tok _(no MCP)_       |    6,380 tok _(17 tools)_     |      8,007 tok _(22 LSP)_       |      2,999 tok _(8 tools)_      |    🔺 16,670 tok _(17 tools)_    |

<details>
<summary>Cấu hình Harbor 0.28.0, thông số kho mã nguồn &amp; đánh đổi minh bạch</summary>

- **Harness & kiểm toán chống rò rỉ:** Chạy qua **Harbor 0.28.0** (`LocalMacEnvironment`, cô lập `HOME` và `mcp_config.json` riêng cho từng trial, tổng 144 trial trên 2 model). Script verifier tự động kiểm chứng tên symbol, file caller và luồng thực thi trong `answer.json`. Kiểm toán chống rò rỉ: `0/120` trial đối thủ và `no-mcp` truy cập `.rem-graph/` hoặc `docs/remgraph/`.
- **Hai kho mã nguồn:**
  - `sculta` (`wrong-nebula/sculta`): 300 file, ~95.7K LOC Rust workspace (30 terms, 8 flows; 6 bài toán tất định).
  - `enterprise-private`: 15,178 file, ~2.49M LOC monorepo nội bộ TypeScript/NestJS/React (302 terms, 83 flows; 6 bài toán tất định).
- **Đánh đổi minh bạch:**
  - **Thời gian Cold Index:** `CBM 0.13.0` (`48.15 s`) và `CodeGraph 1.6.7` (`115.6 s`) lập chỉ mục lạnh nhanh hơn trên `enterprise-private` vì không tạo vector ngữ nghĩa offline. RemGraph (`149.6 s`) dựng đồng thời đồ thị đầy đủ và vector ngữ nghĩa trên CPU, đổi lại nhanh hơn **13×–113×** ở incremental sync (`2.15 s` so với `28.97 s – 243.76 s`) với Peak RAM chỉ **1.31 GB**.
  - **Thời gian wall trên `sculta` (Neon Medium):** `no-mcp` kết thúc nhanh hơn (`237.3 s` so với `310.0 s`) với số lượt ít hơn nhẹ (`6.2T` so với `6.5T`), nhưng RemGraph cắt giảm tới **63.1%** tổng token (`452.8K` so với `1.23M`).

</details>

Biểu đồ tương tác, chuyển đổi model và chi tiết 12 bài toán:
[remgraph.xyz/vi/benchmarks](https://remgraph.xyz/vi/benchmarks) · Phương pháp đầy đủ và dữ liệu
gốc: [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison).

---

## Layer-Lens: một index dùng chung cho mọi git worktree <a href="https://remgraph.xyz/vi/layer-lens"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/layer-lens%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Khám phá Layer-Lens trên remgraph.xyz" /></a>

Cách lập chỉ mục theo từng thư mục vỡ trận ngay khi bạn mở nhiều phiên `git worktree` song song.
Layer-Lens giữ một kho SQLite vật lý và một vùng vector ánh xạ bộ nhớ (mmap) duy nhất dưới `main`,
còn mỗi nhánh worktree mở một **lens** gọn nhẹ, tách biệt hoàn toàn nằm trên nền dùng chung đó.

```text
main                    ── root layer: bản chụp sạch do daemon chính phục vụ
 └─ buffer/<feature>    ── feature layer dùng chung, ghim theo epoch của main
     └─ ticket/<f>/1    ── delta layer: chỉ lưu các dòng nhánh này thay đổi (+3.0 MiB)
```

Nhánh con chỉ lưu phần chênh lệch của riêng mình, dùng chung vector gốc không nhân bản và giữ nguyên
mọi lệnh CLI, MCP tool lẫn màn hình Viewer. Khi còn tồn tại nhánh con, root `sync` chỉ commit từ
worktree `main` sạch để thay đổi nháp không rò xuống dưới. Nhánh con tự tạm dừng sync khi đang
`git merge` hoặc `git rebase` (thử lại mỗi 30 s) và neo lại bằng `rem-graph sync --reanchor` hoặc
`[layers] reanchor = "auto"`.

### Hiệu quả đo kiểm (ticket sửa 20 file trên monorepo 39,451 file, 20,039 file mã nguồn được index)

| Chỉ số                   | Tạo lại toàn bộ index |        Layer-Lens con (`init --parent`) | Lợi thế                       |
| :----------------------- | --------------------: | --------------------------------------: | :---------------------------- |
| Thời gian khởi tạo index |                 261 s |                               **8.1 s** | **Nhanh hơn 32×**             |
| Dung lượng đĩa tăng thêm |             2,949 MiB |                             **3.0 MiB** | **Nhỏ hơn 980×**              |
| Peak RSS lúc khởi tạo    |               1.4 GiB |                             **391 MiB** | **RAM thấp hơn 3.6×**         |
| Độ trễ `callers` (p50)   |                 10 ms |                               **10 ms** | Không phát sinh overhead view |
| Cô lập nhánh             |         Copy thủ công | **Tuyệt đối** (đồ thị riêng từng nhánh) | Không rò ngữ cảnh giữa nhánh  |

```bash
rem-graph init ~/src/app                                # 1. index main một lần (root + daemon)
git -C ~/src/app worktree add ../app-t1 -b ticket/f/1
rem-graph init ~/src/app-t1 --parent ~/src/app          # 2. gắn child layer (~8.1 s / 3.0 MiB)
rem-graph layers ~/src/app                              # 3. xem các nhánh, nhánh cha, pin và trạng thái
rem-graph sync --reanchor ~/src/app-t1                  # 4. cập nhật pin sau khi rebase
rem-graph layers prune --merged -p ~/src/app            # 5. dọn các layer của nhánh đã merge
```

<details>
<summary>Cơ chế lưu trữ bên trong &amp; quy trình đa agent</summary>

#### Layer-Lens hoạt động thế nào ở tầng lưu trữ

1. **Một kho MVCC SQLite duy nhất:** các bảng nền có phiên bản (`l_nodes`, `l_edges`, `l_files`,
   `l_chunks`) theo dõi `rid`, `layer`, `born`, `died` cùng bảng `hidden` và mốc ghim tổ tiên
   `layer_lens`.
2. **Không phải viết lại truy vấn:** khi mở worktree, kết nối SQLite dựng bảng loại trừ tạm, các
   view chuẩn (`nodes`, `edges`, `files`, `chunks`) và trigger `INSTEAD OF` để mọi truy vấn hiện có
   chạy nguyên vẹn ở mức 10 ms p50.
3. **Vùng vector mmap dùng chung:** một segment căn lề 64 byte (`vectors/root-<epoch>-<rev>.seg`)
   được ánh xạ một lần vào RAM và lọc theo mốc ghim của từng nhánh con.

#### Quy trình đa agent trên `main` và worktree song song

- **Đánh giá rủi ro trước PR trên `main`:** agent review chạy `callers`, `impact` và `flows` trên
  daemon `main` sạch (9 ms p50 trên monorepo 39k file) ngay trước khi mở PR.
- **Viết spec bám sát code trên `main`:** agent lập kế hoạch kết hợp `explore`, `terms` và `flows`
  để đính kèm đúng file, symbol cần mở rộng và ràng buộc `note`.
- **Tài liệu kiến trúc tự cập nhật trên `main`:** agent tài liệu làm mới sơ đồ module trực tiếp từ
  đồ thị.
- **Nhiều worktree ticket chạy song song:** mở 5–10 worktree `ticket/<feature>/<id>` cô lập ở mức
  8.1 s / 3.0 MiB mỗi nhánh, thấy toàn bộ `main` cộng phần sửa cục bộ mà không ảnh hưởng nhánh khác.

</details>

Hướng dẫn: [Layer-Lens](https://remgraph.xyz/vi/docs/guide/layer-lens) · Schema:
[Data Model](https://remgraph.xyz/docs/dev/data-model#layered-storage) · Cờ CLI:
[CLI Reference](https://remgraph.xyz/docs/reference/cli#rem-graph-init---parent--child-layers-of-one-index).

---

## Terms: ánh xạ ngôn ngữ đội ngũ sang symbol trong code <a href="https://remgraph.xyz/vi/search"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/search%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Khám phá Terms Gate trên remgraph.xyz" /></a>

Ticket và tài liệu spec ghi `"sign up"`, `"payment slip"` hay `"ansi escape stripping"`, trong khi
code đặt tên là `EnrollmentController.create`, `ReceiptService` và `strip_ansi`. Một **term** ánh xạ
cụm từ quen thuộc của đội ngũ sang đúng symbol chỉ bằng một dòng. Khi câu hỏi chứa cụm từ đã khai
báo, **Terms Gate** đưa thẳng tới đúng điểm neo ngay lần đầu mà không cần gọi LLM.

`.rem-graph/terms.json`

```json
{
  "terms": {
    "sign up": ["EnrollmentController.create"],
    "enroll a student": ["EnrollmentController.create"],
    "pupil": ["StudentService", "enrollStudent"],
    "payment slip": "ReceiptService"
  }
}
```

### Độ chính xác đo kiểm (monorepo 39,451 file, 20,039 file mã nguồn được index)

| Tập truy vấn (84 term, 328 câu hỏi)                    | RemGraph (chưa có terms) | RemGraph (có terms) | CodeGraph Rust |
| :----------------------------------------------------- | -----------------------: | ------------------: | -------------: |
| Cụm từ đã khai báo (`explore` khớp)                    |                    17.3% |           **96.4%** |            10% |
| Cụm từ đã khai báo (`semantic` top-5 chứa định nghĩa)¹ |                     1.2% |           **85.1%** |              – |
| Cụm từ đối chứng không khai báo term (`explore`)       |                **23.7%** |           **23.7%** |             7% |
| 60 tác vụ commit (tìm điểm neo bằng tiếng Anh)         |                **57.7%** |           **57.7%** |             7% |

¹ Lần đo sau, trên 13,528 file đã index của cùng dự án, 168 truy vấn; các hàng khác thuộc lần đo đầu.
Đáp án chính là tên đã khai báo, nên con số này cho thấy cơ chế, không phải độ chính xác với câu hỏi
bất kỳ ([phương pháp](../benchmark-comparison.md#terms)).

- **Không làm nhiễu truy vấn ngoài danh sách:** nhóm cụm từ đối chứng giữ nguyên 23.7%. Terms Gate
  chỉ kích hoạt khi gặp cụm từ đã khai báo, sau đó chuyển tiếp cho BM25/FTS5, mô hình offline 32 MB
  `minishlab/potion-code-16M-v2` (tuỳ chọn) và bước duyệt đồ thị tree-sitter.
- **Đa ngôn ngữ và hỗ trợ bỏ dấu:** với `[terms] ignore_diacritics = true`, `cafe` khớp `café` và
  tiếng Việt không dấu khớp cụm từ có dấu. Khớp hoạt động theo ranh giới từ (chưa tách từ tiếng
  Trung hoặc Nhật không có khoảng trắng).
- **Kiểm tra trong CI:** chạy `rem-graph terms check -p .` trong CI để báo lỗi ngay khi symbol đã
  ánh xạ bị đổi tên hoặc xoá (`rem-graph terms guide` in quy ước viết). Tắt embedding bất kỳ lúc nào
  bằng `REM_GRAPH_SEMANTIC=0` hoặc `REM_GRAPH_NO_MODEL=1`.

Hướng dẫn: [Terms](https://remgraph.xyz/vi/docs/guide/terms) · Phương pháp đo:
[Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison).

---

## Flows: giữ thay đổi đi đúng luồng nghiệp vụ thật <a href="https://remgraph.xyz/vi/docs/guide/flows"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/guide/flows%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Đọc hướng dẫn Business Flows trên remgraph.xyz" /></a>

Call graph tĩnh thường đứt đoạn ở các ranh giới runtime: event bus, hàng đợi, interface dùng
dependency injection, màn hình UI, file cấu hình và bài test e2e. Một **Business Flow** khai báo các
mốc nối đó một lần duy nhất, kèm ghi chú `note` đặt đúng vị trí mà lập trình viên hoặc agent rất dễ
tạo thêm một nhánh xử lý song song.

> **Business Flows và Terms khác nhau thế nào:** một **term** trả lời _"cụm từ nghiệp vụ này ứng với
> symbol nào?"_ và tăng độ phủ tìm kiếm. Một **Business Flow** trả lời _"hành vi này còn liên quan
> đến những bước nào khác?"_ sau khi đã khớp symbol hoặc cụm từ. Trường `phrases` của flow chỉ quyết
> định hiển thị và không thay đổi kết quả tìm kiếm. (Trong RemGraph Viewer UI, **Execution Flow**
> `#/flow` vẽ đường gọi tĩnh A → B, còn **Business Flows** `#/flows` hiển thị các luồng khai báo
> này.)

`.rem-graph/flows/student-enrollment.json`

```json
{
  "id": "student-enrollment",
  "title": "Student enrollment",
  "description": "A student picks a course; the seat is checked, saved, announced.",
  "phrases": ["enroll a student", "sign up"],
  "steps": [
    { "role": "entry", "symbol": "EnrollmentController.create" },
    {
      "role": "logic",
      "symbol": "EnrollmentService.enroll",
      "note": "New enrollment kinds go here, not in a new service."
    },
    {
      "role": "event",
      "symbol": "EnrollmentCreatedHandler.handle",
      "via": "event enrollment.created"
    },
    { "role": "test", "file": "test/enrollment.e2e-spec.ts" }
  ]
}
```

- **Nhắc ràng buộc trước khi xem code:** khi khớp cụm từ nhiều từ, `explore` mở đầu bằng mục
  `### Flows this question names` (gồm các bước, `path:line`, `via` và `note`) trước phần trích mã
  nguồn. `node` và `impact` gắn nhãn bước; `flows show <id>` và `rem_graph_flow` xem toàn bộ hoặc
  khung gọn `--outline`.
- **Rà soát theo diff và kiểm tra trong CI:** tạo nhanh bản nháp từ symbol đầu vào với
  `rem-graph flows draft <symbol> -p .`, kiểm tra các luồng bị ảnh hưởng trước khi merge bằng
  `rem-graph flows touched -p . --base origin/main`, và khóa cổng CI với `rem-graph flows check -p .`
  (55 / 55 luồng production khớp sạch trên monorepo 39k file).
- **Theo dõi cùng Git:** lưu flow trong thư mục có quản lý phiên bản (ví dụ `docs/flows`) qua cấu
  hình `[flows] dir = "docs/flows"` trong `.rem-graph/config.toml`. Thay đổi có hiệu lực ngay mà
  không cần sync lại.

Hướng dẫn: [Business Flows](https://remgraph.xyz/vi/docs/guide/flows).

---

## Agent Guard Hooks: giữ coding agent đi trên graph <a href="https://remgraph.xyz/vi/hooks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/hooks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Khám phá Agent Guard Hooks trên remgraph.xyz" /></a>

Ngay cả khi đã nối MCP, coding agent vẫn hay quay lại vòng lặp `rg` thô và đọc trọn file 1,000 dòng.
Lệnh `rem-graph install --target=auto --yes --init` cài 3 hook cấp dự án cho Claude Code
(`.claude/`), Antigravity (`.agents/`), Codex (`.codex/`) và Cursor / Grok Build (`.cursor/`), hoàn
toàn không đụng vào cấu hình global:

| Hook                      | Điểm chặn                                            | Quy tắc áp dụng                                                                                                                                                                                                                                       |
| :------------------------ | :--------------------------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **`search-method-guard`** | `PreToolUse` (`Bash`, `Grep`, `explore`, `semantic`) | Chỉ `rg`/`grep` cấu trúc trên mã đã index sang `rem_graph_search`/`node`/`callers`, nhắc khi gọi `explore` cho một symbol đơn lẻ hoặc xin snippet từ `semantic`. Claude Code và Codex vẫn chạy lệnh kèm lời nhắc; Cursor và Antigravity từ chối lệnh. |
| **`large-read-guard`**    | `PreToolUse` (`Read`, `read_file`, `view_file`)      | Giới hạn lần đọc quá 250 dòng hoặc 25,000 ký tự còn lát cắt 200 dòng. Với file Markdown dài, tự chạy `rem-graph node <path> --symbols-only --strict` và đính kèm mục lục tiêu đề.                                                                     |
| **`ponytail`**            | `SessionStart`, `UserPromptSubmit`, `SubagentStart`  | Hook kỷ luật prompt nhắc agent giữ diff gọn và đúng phạm vi thay vì sửa lan tràn (chế độ `lite`, mặc định `full`, `ultra`; gõ `stop ponytail` để tạm tắt). Tự khử trùng lặp nếu máy đã cài Ponytail mức global.                                       |

Thêm `--no-hooks` để bỏ qua bước cài hook, hoặc gỡ sạch bằng `rem-graph uninstall --target=auto --yes`.
Hướng dẫn: [Agent Guard Hooks](https://remgraph.xyz/vi/docs/guide/hooks).

---

## RemGraph Viewer UI: soi codebase ngay trên máy <a href="https://remgraph.xyz/vi/viewer"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/viewer%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Khám phá RemGraph Viewer UI trên remgraph.xyz" /></a>

Duyệt trực tiếp bất kỳ kho mã đã index nào từ `.rem-graph/` trên trình duyệt. Toàn bộ ứng dụng
Svelte được nhúng sẵn bên trong binary `rem-graph`, chỉ lắng nghe trên loopback (`127.0.0.1:4747`)
và kiểm tra `Host` cùng `Origin` ở mọi request.

```bash
REM_GRAPH_UI=1 rem-graph ui                # mở RemGraph Viewer UI trên 127.0.0.1:4747
REM_GRAPH_UI=1 rem-graph ui --no-open      # in URL mà không tự mở trình duyệt
REM_GRAPH_UI=1 rem-graph ui --read-only    # tắt mọi thao tác ghi đĩa (trails, flows, terms)
```

| Thứ tự | Màn hình                    | Route                   | Nội dung kiểm tra                                                                                                                 |
| :----: | :-------------------------- | :---------------------- | :-------------------------------------------------------------------------------------------------------------------------------- |
|   1    | **Start**                   | `#/`                    | Cấu trúc index, symbol có nhiều caller, điểm vào, tỉ lệ ngôn ngữ và tóm tắt Flows, Terms, Layer-Lens cùng trail đã lưu.           |
|   2    | **Symbol & Type Hierarchy** | `#/symbol`              | Giao diện 3 cột: caller bên trái, mã nguồn gốc kèm link call-site ở giữa, callee và phạm vi ảnh hưởng 3 bước bên phải.            |
|   3    | **Execution Flow**          | `#/flow`                | Đường gọi hàm tĩnh A → B kèm độ tin cậy, bước nối ranh giới tổng hợp và tìm đường dẫn nhanh `Ctrl+K / ⌘K`.                        |
|   4    | **Architecture Map**        | `#/architecture`        | Sơ đồ module theo tầng phụ thuộc, phát hiện vòng lặp phụ thuộc ở cấp file, đếm cạnh liên module và xuất SVG/PNG một chạm.         |
|   5    | **Business Flows**          | `#/flows`               | Các luồng nghiệp vụ đã khai báo phân nhóm theo vai trò (`confirmed` và `hypothetical`) kèm `via` và ghi chú `note`.               |
|   6    | **Terms**                   | `#/terms`               | Tra cứu trực tiếp `.rem-graph/terms.json`, kết quả xếp hạng BM25 + semantic và nguồn gốc khớp.                                    |
|   7    | **Layer-Lens**              | `#/layers`              | Layer gốc và các layer con theo worktree, mốc pin nhánh cha, trạng thái cô lập nhánh và dung lượng delta.                         |
|   8    | **Dead Code & File**        | `#/dead-code`, `#/file` | Rà soát symbol không được tham chiếu có bộ lọc loại trừ tường minh, trình đọc file gốc và trail đã lưu (`.rem-graph/ui/trails/`). |

Hướng dẫn: [RemGraph Viewer UI](https://remgraph.xyz/vi/docs/guide/viewer) · Tham chiếu:
[Viewer UI Reference](https://remgraph.xyz/docs/reference/ui).

---

## Shared daemon: tối ưu cho laptop chạy đa agent <a href="https://remgraph.xyz/vi/docs/guide/keeping-current"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/guide/keeping-current%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Đọc hướng dẫn Giữ index luôn mới trên remgraph.xyz" /></a>

Thay vì để nhiều IDE và agent tranh nhau lock ghi SQLite, RemGraph chạy một local daemon dùng chung
cho mỗi index (hoặc mỗi vùng trong kho phân tầng). Trên monorepo đối chiếu 39k file, tiến trình ghi
đơn giữ lock cấp OS này điều phối file watching, đồng bộ tăng dần (0.65 s khi không đổi, 1.9 s khi
sửa 1 file, peak RAM 70–525 MiB; trên `TypeScript` 424K LOC sync 1 file mất 60–68 ms), bộ đệm truy
vấn nóng và bảng embedding 32 MB.

Ba tùy chọn trong `.rem-graph/config.toml` tự nạp lại mà không cần khởi động lại daemon:

```toml
[daemon]
share_queries = true      # định tuyến mọi phiên MCP về một daemon nóng; false: tự đọc trực tiếp
memory_limit_mb = 1536    # thoát sạch để trả RAM khi vượt ngưỡng; đặt 0 để tắt
log_retention_days = 7    # tự dọn bản ghi daemon.log cũ hơn N ngày; đặt 0 để giữ toàn bộ
```

- **Dùng chung bộ đệm (`share_queries`):** Claude Code, Cursor, Zed, Codex và CLI cùng kết nối mà
  chỉ nạp cache và bảng embedding đúng một lần vào RAM.
- **Giữ RAM laptop ổn định (`memory_limit_mb`):** sau các đợt pull hoặc rebase lớn, daemon thoát
  sạch để trả bộ nhớ trong khi các phiên MCP đang mở chuyển sang đọc trực tiếp trong tiến trình,
  không rơi bất kỳ tool call nào.
- **Tự dọn log (`log_retention_days`):** `daemon.log` tự cắt lọc khi khởi động và sau mỗi 24 giờ.
  Với CI job không trạng thái, đặt `REM_GRAPH_NO_DAEMON=1`; dọn lock cũ bằng `rem-graph unlock .`.

Hướng dẫn: [Giữ index luôn mới](https://remgraph.xyz/vi/docs/guide/keeping-current).

---

## Ngôn ngữ hỗ trợ <a href="https://remgraph.xyz/docs/reference/languages"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/languages%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Xem Ngôn ngữ hỗ trợ trên remgraph.xyz" /></a>

RemGraph phân tích 38 language ID cho mã nguồn và template vào chung một schema đồ thị:

| Nhóm                     | Ngôn ngữ & framework hỗ trợ                                                                                               |
| :----------------------- | :------------------------------------------------------------------------------------------------------------------------ |
| **Hệ thống & lõi**       | Rust · Go · C · C++ · C# · Zig · Swift · Kotlin · Java · Scala · Dart                                                     |
| **Web & kịch bản**       | TypeScript · TSX · JavaScript · JSX · Python · Ruby · PHP · Lua · Elixir · OCaml · Haskell · Bash · ArkTS · Pascal · CFML |
| **Template & framework** | Vue · Svelte · Astro · HTML / Embedded Templates · Godot (`GDScript`, `.tscn`, `.tres`, `project.godot`) · Tauri IPC      |

Phạm vi từng tier và quy tắc phân giải:
[Supported Languages](https://remgraph.xyz/docs/reference/languages) · Trích xuất Godot:
[Godot Support](https://remgraph.xyz/docs/reference/godot).

---

## Tính xác định và an toàn <a href="https://remgraph.xyz/vi/docs/privacy"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/privacy%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Đọc Quyền riêng tư & Local-First trên remgraph.xyz" /></a>

RemGraph duy trì ID node ổn định theo byte, tập fixture chuẩn, thứ tự kết quả xác định, truy cập hệ
thống tệp bó gọn trong phạm vi dự án, RemGraph Viewer UI chỉ chạy trên loopback và cơ chế đóng an
toàn khi gặp mơ hồ. Lệnh `sync` tăng dần được kiểm chứng liên tục so với lần dựng lại toàn phần. Đồ
thị tĩnh tự nó không quan sát được reflection, dynamic dispatch hay event bus; hãy dùng
[Business Flows](#flows-giữ-thay-đổi-đi-đúng-luồng-nghiệp-vụ-thật) để khai báo tường minh các ranh
giới đó.

Xem [Data Model](https://remgraph.xyz/docs/dev/data-model),
[Equivalence](https://remgraph.xyz/docs/dev/equivalence) và [`SECURITY.md`](../../SECURITY.md).

<details>
<summary>Tra cứu nhanh xử lý sự cố</summary>

| Triệu chứng                                             | Nguyên nhân thường gặp                                      | Cách xử lý                                                                                                                           |
| :------------------------------------------------------ | :---------------------------------------------------------- | :----------------------------------------------------------------------------------------------------------------------------------- |
| `explore` bỏ lỡ cụm từ của đội ngũ                      | Chưa khai báo cụm từ, `terms.json` lỗi hoặc thiếu model     | Thêm [term](#terms-ánh-xạ-ngôn-ngữ-đội-ngũ-sang-symbol-trong-code); chạy `rem-graph terms check -p .` và `rem-graph status . --json` |
| Bước trong flow báo `missing`, `ambiguous` hoặc `moved` | Symbol bị đổi tên hoặc trùng tên ở nhiều file               | Chạy `rem-graph flows check -p .`, rồi cập nhật `symbol` hoặc chỉ định `file`                                                        |
| Kết quả mở đầu bằng "edited since the last index sync"  | File đã bị sửa sau lần sync gần nhất                        | Đọc các file được liệt kê; chạy `rem-graph sync .` nếu không có watcher đang chạy                                                    |
| Root `sync` từ chối và liệt kê các đường dẫn bị sửa     | Có child layer đang hoạt động trong khi worktree `main` bẩn | Commit hoặc stash trên `main`; truy vấn đọc vẫn trả lời từ lần sync sạch gần nhất                                                    |
| Worktree yêu cầu `init --parent`                        | Nhánh chưa đăng ký layer                                    | Chạy `rem-graph init <worktree> --parent <parent>`                                                                                   |
| Daemon khởi động lại sau một lần sync nặng              | RAM vượt ngưỡng `memory_limit_mb` và tự giải phóng sạch     | Tăng `memory_limit_mb` (hoặc đặt `0` để tắt); kiểm tra `daemon.log`                                                                  |
| Lock cũ còn sót lại sau sự cố crash đột ngột            | Daemon trước thoát bất thường khi đang giữ lock             | Chạy `rem-graph unlock .`                                                                                                            |

Xem thêm hướng dẫn chẩn đoán:
[Troubleshooting](https://remgraph.xyz/docs/reference/troubleshooting).

</details>

---

## Phát triển

```bash
git clone https://github.com/HungNguyenThac/rem-graph.git
cd rem-graph
make hooks
make check
```

`make check` (`make ci`) chạy toàn bộ pipeline kiểm chứng cục bộ; `make ui-check` kiểm tra, chạy
test và đối chiếu từng byte gói RemGraph Viewer UI nhúng sẵn; `make pre-ci` bổ sung đóng gói release
và smoke test. Đọc [`CONTRIBUTING.md`](../../CONTRIBUTING.md) và [`AGENTS.md`](../../AGENTS.md)
trước khi mở pull request.

## Tài liệu <a href="https://remgraph.xyz/vi/docs/"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Xem Tài liệu trên remgraph.xyz" /></a>

Tài liệu đầy đủ, hướng dẫn (EN / ZH / VI) và tài liệu kiến trúc đều đặt tại
**[remgraph.xyz/vi/docs](https://remgraph.xyz/vi/docs/)**:

| Hướng dẫn (`remgraph.xyz`)                                                                            | Tài liệu tham chiếu chuyên sâu (`remgraph.xyz`)                                                                                                                                   |
| :---------------------------------------------------------------------------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [Bắt đầu nhanh](https://remgraph.xyz/vi/docs/guide/quick-start) — index & truy vấn trong 2 phút       | [Trang chủ tài liệu](https://remgraph.xyz/vi/docs/) — bản đồ hướng dẫn & tài liệu đầy đủ                                                                                          |
| [Layer-Lens](https://remgraph.xyz/vi/docs/guide/layer-lens) — cô lập nhánh đa worktree                | [Architecture](https://remgraph.xyz/docs/dev/architecture) — kiến trúc workspace & runtime                                                                                        |
| [Terms](https://remgraph.xyz/vi/docs/guide/terms) — ánh xạ từ vựng nghiệp vụ                          | [CLI Reference](https://remgraph.xyz/docs/reference/cli) — đầy đủ lệnh con CLI, cờ & ví dụ                                                                                        |
| [Business Flows](https://remgraph.xyz/vi/docs/guide/flows) — pipeline khai báo & kiểm tra CI          | [MCP Reference](https://remgraph.xyz/docs/reference/mcp) — transport, tool & cấu hình client                                                                                      |
| [Agent Guard Hooks](https://remgraph.xyz/vi/docs/guide/hooks) — read/search guard & ponytail          | [Viewer UI Reference](https://remgraph.xyz/docs/reference/ui) — tham chiếu RemGraph Viewer UI                                                                                     |
| [RemGraph Viewer UI](https://remgraph.xyz/vi/docs/guide/viewer) — hướng dẫn UI cục bộ 10 view         | [Data Model](https://remgraph.xyz/docs/dev/data-model) — SQLite schema & lưu trữ phân tầng                                                                                        |
| [Giữ index luôn mới](https://remgraph.xyz/vi/docs/guide/keeping-current) — shared daemon & sync       | [Supported Languages](https://remgraph.xyz/docs/reference/languages) — 38 language ID & phạm vi hỗ trợ                                                                            |
| [Cấu hình](https://remgraph.xyz/vi/docs/guide/configuration) — `config.toml` & biến môi trường        | [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison) — số liệu benchmark đa công cụ                                                                         |
| [Quyền riêng tư & local-first](https://remgraph.xyz/vi/docs/privacy) — không telemetry & chạy air-gap | [Equivalence](https://remgraph.xyz/docs/dev/equivalence) · [Troubleshooting](https://remgraph.xyz/docs/reference/troubleshooting) · [`UPSTREAM.md`](../upstream-sync/UPSTREAM.md) |

## Ghi nhận

RemGraph được phát triển kế thừa từ [sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust)
(xem [`NOTICE`](../../NOTICE)). Xin cảm ơn [sunerpy](https://github.com/sunerpy) đã xây dựng và duy
trì bản cài đặt Rust ban đầu làm nền tảng cho dự án này.

## Giấy phép

MIT — xem [`LICENSE-MIT`](../../LICENSE-MIT).
