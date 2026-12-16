<div align="center">

<a href="#vì-sao-chọn-remgraph">
  <img src="../site/public/rem-graph-logo.svg" width="56" height="56" alt="RemGraph" />
</a>

# RemGraph

**Code graph engine xác định cho developer và AI agent.**

_Hiểu codebase ở mức mili giây xuyên suốt mọi Git branch, bằng chính ngôn ngữ của đội ngũ bạn._<br />
_Tree-sitter AST · SQLite/FTS5 · Layer-Lens worktree · Embedding offline 32 MB · Guard Hooks · Local Viewer UI — tất cả trong một binary Rust native._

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
  <a href="#cài-đặt">Cài đặt</a> ·
  <a href="#layer-lens-một-index-dùng-chung-cho-mọi-nhánh-và-mọi-agent">Layer-Lens</a> ·
  <a href="#terms-kết-nối-ngôn-ngữ-đội-ngũ-với-tên-symbol-trong-code">Terms</a> ·
  <a href="#flows-giữ-mọi-thay-đổi-đi-đúng-luồng-nghiệp-vụ-thật">Flows</a> ·
  <a href="#agent-guard-hooks-giữ-coding-agent-luôn-đi-trên-graph">Guard Hooks</a> ·
  <a href="#remgraph-viewer-ui-trực-quan-hóa-codebase-ngay-trên-máy">Viewer UI</a> ·
  <a href="#benchmarks">Benchmarks</a> ·
  <a href="#bắt-đầu-nhanh">Bắt đầu nhanh</a> ·
  <a href="#mcp">MCP</a> ·
  <a href="#tài-liệu">Tài liệu</a>
</p>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-overview-dark.svg" />
  <img src="../site/public/rem-graph-overview-light.svg" width="960" alt="Kiến trúc RemGraph: mã nguồn và tri thức miền đi vào một binary Rust native duy nhất với MVCC SQLite/FTS5, Layer-Lens, embedding offline 32 MB và shared daemon, phục vụ MCP, CLI, Guard Hooks và Browser Viewer cục bộ." />
</picture>

</div>

<br />

> [!TIP]
> **Index một lần. Cô lập từng branch. Soi rõ từng flow.**
> Chạy một shared daemon duy nhất trên `main` để các agent review, lập kế hoạch và viết tài liệu truy
> vấn đồ thị codebase sạch trong **9 ms**, trong khi các coding agent chạy song song mở các layer
> `git worktree` cô lập chỉ trong **8.1 s / 3.0 MiB** — không gọi LLM, không cần API key và không có
> dòng mã nguồn nào rời khỏi máy bạn.

---

## Vì sao chọn RemGraph <a href="https://remgraph.xyz/vi/engine"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/engine%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Khám phá Engine trên remgraph.xyz" /></a>

Các coding agent thường đốt sạch context window khi quét `rg` mù quáng qua những repo lớn, bỏ sót
từ vựng sản phẩm, đứt mạch tại các ranh giới sự kiện bất đồng bộ, và làm nghẽn laptop của developer
mỗi khi nhiều phiên `git worktree` song song nhân bản các index nặng hàng gigabyte.

RemGraph thay thế việc tìm kiếm text rời rạc bằng một knowledge graph cục bộ bền vững — symbol là
các node ổn định theo từng byte, còn lời gọi hàm, import, kế thừa và kiểu dữ liệu là các edge đã
phân giải — đóng gói gọn trong một binary Rust native tích hợp sẵn SQLite, **38** extractor cho ngôn
ngữ/template và hỗ trợ MCP stdio/HTTP cho **15+** coding agent.

### Một binary cục bộ, ba tầng năng lực

| Tầng                                                                               | Dành cho                           | Giá trị mang lại                                                                                                                                                           |
| :--------------------------------------------------------------------------------- | :--------------------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Core Graph Engine**                                                              | Developer & AI agent               | Trích xuất Tree-sitter AST, MVCC SQLite/FTS5, `callers`/`impact` **9 ms p50**, embedding CPU offline **32 MB** (`potion-code-16M-v2`), Terms Gate và Business Flows.       |
| [**Layer-Lens**](#layer-lens-một-index-dùng-chung-cho-mọi-nhánh-và-mọi-agent)      | Các nhánh `git worktree` song song | Một kho SQLite + vector mmap dùng chung trên `main` với delta layer cô lập theo nhánh chỉ **3.0 MiB / 8.1 s** cho mỗi ticket — **nhẹ hơn 980×** so với copy toàn bộ index. |
| [**RemGraph Viewer UI**](#remgraph-viewer-ui-trực-quan-hóa-codebase-ngay-trên-máy) | Review kiến trúc & luồng xử lý     | Trình xem trình duyệt nhúng gồm **10 view** chạy trên `127.0.0.1` cho Symbol trail, Flow strip, Architecture Map, Business Flows, Query Terms, Layer-Lens và Dead Code.    |

### Sáu hệ thống thực chiến xây trên nền graph

| Hệ thống                                                                           | Bài toán giải quyết                                      | Kết quả đã đo kiểm                                                                    |
| :--------------------------------------------------------------------------------- | :------------------------------------------------------- | :------------------------------------------------------------------------------------ |
| [**Layer-Lens**](#layer-lens-một-index-dùng-chung-cho-mọi-nhánh-và-mọi-agent)      | Nhiều worktree song song nhân bản index hàng GB          | **8.1 s · 3.0 MiB** mỗi child layer (**nhẹ hơn 980×**, **10 ms** p50)                 |
| [**Terms Gate**](#terms-kết-nối-ngôn-ngữ-đội-ngũ-với-tên-symbol-trong-code)        | Spec sản phẩm dùng từ ngữ đội ngũ, không dùng tên symbol | Tỉ lệ trúng `explore` tăng **17% → 96%** trên cụm từ khai báo (**0%** lệch tập ngoài) |
| [**Business Flows**](#flows-giữ-mọi-thay-đổi-đi-đúng-luồng-nghiệp-vụ-thật)         | Graph tĩnh dừng lại ở event, queue, UI & e2e spec        | **55 / 55** production flow phân giải sạch; `flows touched` theo diff & CI gate       |
| [**Agent Guard Hooks**](#agent-guard-hooks-giữ-coding-agent-luôn-đi-trên-graph)    | Agent quay lại dùng `grep` và đọc nguyên file 1,000 dòng | **3** hook cục bộ theo project trên **4** client (giới hạn `250` dòng / `25K` ký tự)  |
| [**RemGraph Viewer UI**](#remgraph-viewer-ui-trực-quan-hóa-codebase-ngay-trên-máy) | Đọc call tree sâu trên terminal chữ thuần khó theo dõi   | **10** view trực quan trên loopback `127.0.0.1`, hỗ trợ xuất SVG & PNG                |
| [**Shared Daemon**](#shared-daemon-tối-ưu-cho-laptop-chạy-nhiều-agent)             | Nhiều IDE và agent tranh chấp lock DB và ngốn RAM        | RAM khi sync chỉ **70–525 MiB** (**thấp hơn 10×–80×**), fallback không gián đoạn      |

---

## Cài đặt <a href="https://remgraph.xyz/vi/download"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/download%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Tải RemGraph trên remgraph.xyz" /></a>

### Trình cài đặt bản phát hành đã xác thực

Tải bản lưu trữ đúng nền tảng, kiểm tra checksum SHA-256 đối chiếu với `SHA256SUMS` và cài đặt
binary `rem-graph` native:

```sh
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

```powershell
# Windows PowerShell 5.1+
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

Trình cài đặt cũng tải bảng embedding tĩnh **32 MB** `potion-code-16M-v2` (được ghim theo revision
và SHA-256) để phục vụ semantic search offline trên CPU. Đặt `REM_GRAPH_NO_MODEL=1` để bỏ qua hoặc
`REM_GRAPH_MODEL_PATH` để chọn đường dẫn riêng
([chi tiết](https://remgraph.xyz/vi/docs/guide/install#mô-hình-tìm-kiếm-ngữ-nghĩa-semantic)).

### Build từ Git

SQLite đã được đóng gói sẵn — không cần cài SQLite header của hệ thống:

```bash
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
# hoặc từ bản clone cục bộ:
cargo install --locked --path crates/rem-graph-cli
```

<details>
<summary>Ghim phiên bản release, gói build sẵn &amp; xác minh provenance</summary>

Ghim đúng một release tag cụ thể:

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.sh \
  | REM_GRAPH_VERSION=vX.Y.Z sh
```

```powershell
$env:REM_GRAPH_VERSION = "vX.Y.Z"
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.ps1 | iex
```

Các bản build native đóng gói sẵn trên GitHub Releases (Linux static musl liên kết với `mimalloc`;
bản native cho macOS và Windows):

| Nền tảng            | Target                       | Định dạng |
| :------------------ | :--------------------------- | :-------- |
| Linux x86_64        | `x86_64-unknown-linux-musl`  | `.tar.gz` |
| Linux ARM64         | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS Intel         | `x86_64-apple-darwin`        | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin`       | `.tar.gz` |
| Windows x86_64      | `x86_64-pc-windows-msvc`     | `.zip`    |
| Windows ARM64       | `aarch64-pc-windows-msvc`    | `.zip`    |

Xác minh build provenance bằng GitHub CLI:

```bash
gh attestation verify rem-graph-X.Y.Z-x86_64-unknown-linux-musl.tar.gz \
  --repo HungNguyenThac/rem-graph \
  --signer-workflow HungNguyenThac/rem-graph/.github/workflows/release.yml \
  --deny-self-hosted-runners
```

</details>

---

## Layer-Lens: một index dùng chung cho mọi nhánh và mọi agent <a href="https://remgraph.xyz/vi/layer-lens"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/layer-lens%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Khám phá Layer-Lens trên remgraph.xyz" /></a>

Mô hình mỗi thư mục một index sẽ sụp đổ ngay khi bạn chạy song song nhiều phiên `git worktree`.
**Layer-Lens** xử lý triệt để ngay từ tầng lưu trữ: một kho SQLite vật lý và một vector segment
memory-mapped duy nhất nằm tại `main`, trong khi mỗi branch worktree mở một **lens** siêu nhẹ, cô
lập hoàn toàn lên nền dùng chung đó.

```text
main                    ── root layer: snapshot sạch do main daemon phục vụ
 └─ buffer/<feature>    ── feature layer dùng chung, ghim vào epoch của main
     └─ ticket/<f>/1    ── delta layer: chỉ lưu những dòng nhánh này thay đổi (+3.0 MiB)
```

### Cơ chế hoạt động

1. **Một kho MVCC vật lý duy nhất:** Các bảng gốc có đánh phiên bản (`l_nodes`, `l_edges`, `l_files`,
   `l_chunks`, …) theo dõi `rid`, `layer`, `born` và `died` cùng với tombstone `hidden` và bảng ghim
   tầng cha `layer_lens`. Các nhánh con _chỉ_ lưu các dòng delta của riêng mình.
2. **SQLite lens theo từng kết nối, không cần viết lại truy vấn:** Khi mở bất kỳ worktree nào, hệ
   thống tạo các bảng loại trừ tạm, các view tên chuẩn (`nodes`, `edges`, `files`, `chunks`) và
   trigger `INSTEAD OF`. Mọi lệnh CLI, MCP tool và màn hình Viewer chạy nguyên vẹn ở mức **10 ms**
   p50.
3. **Vector segment memory-mapped dùng chung:** Một segment căn lề 64-byte duy nhất
   (`vectors/root-<epoch>-<rev>.seg`) được map một lần vào RAM và lọc theo pin tầng cha của từng
   nhánh con — embedding không bao giờ bị nhân bản theo từng worktree.
4. **Bảo vệ root sạch & an toàn khi rebase:** Khi đang có child layer, root `sync` chỉ commit từ
   worktree `main` sạch để thay đổi nháp chưa commit không rò rỉ xuống dưới. Child sync tự tạm dừng
   gọn gàng trong lúc `git merge` hoặc `git rebase` (thử lại mỗi 30 s) và neo lại bằng
   `rem-graph sync --reanchor` hoặc `[layers] reanchor = "auto"`.

### Hiệu quả đo kiểm: copy riêng vs. Layer-Lens (ticket 20 file trên monorepo 39,451 file)

| Chỉ số                                  | Full index riêng biệt |                         Layer-Lens child (`init --parent`) | Lợi thế                       |
| :-------------------------------------- | --------------------: | ---------------------------------------------------------: | :---------------------------- |
| Thời gian tạo index                     |                 261 s |                                                  **8.1 s** | **Nhanh hơn 32×**             |
| Dung lượng đĩa phát sinh                |             2,949 MiB |                                                **3.0 MiB** | **Nhẹ hơn 980×**              |
| Peak RSS lúc khởi tạo                   |               1.4 GiB |                                                **391 MiB** | **RAM thấp hơn 3.6×**         |
| Độ trễ `callers` (p50)                  |                 10 ms |                                                  **10 ms** | Không phát sinh overhead view |
| Cô lập nhánh (kiểm chứng `Click 8.1.7`) |         Copy thủ công | **Chính xác** (`unstyle:591` vs `plain_terminal_text:603`) | Không rò rỉ chéo nhánh        |

```bash
rem-graph init ~/src/app                                # 1. index main một lần (root + daemon)
git -C ~/src/app worktree add ../app-t1 -b ticket/f/1
rem-graph init ~/src/app-t1 --parent ~/src/app          # 2. gắn child layer (~8.1 s / 3.0 MiB)
rem-graph layers ~/src/app                              # 3. xem các nhánh, tầng cha, pin & trạng thái
rem-graph sync --reanchor ~/src/app-t1                  # 4. cập nhật pin sau khi rebase
rem-graph layers prune --merged -p ~/src/app            # 5. dọn các layer nhánh đã merge
```

<details>
<summary>Các quy trình multi-agent mở khóa trên <code>main</code> và worktree song song</summary>

- **Kiểm tra rủi ro & blast radius trên `main`:** Review agent truy vấn `callers`, `impact` và
  `flows` trên daemon `main` sạch trong **9 ms** ngay trước khi mở pull request.
- **Viết ticket & spec bám sát code trên `main`:** Planning agent kết hợp `explore`, `terms` và
  `flows` để đính kèm đúng file, symbol cần mở rộng và các ràng buộc `note` ngay từ đầu.
- **Tài liệu kiến trúc sống trên `main`:** Documentation agent làm mới bản đồ module và hướng dẫn
  onboarding trực tiếp từ graph xác định thay vì để wiki bị lạc hậu.
- **Triển khai nhiều ticket đồng thời bằng multi-agent:** Chạy 5–10 worktree
  `ticket/<feature>/<id>` cô lập chỉ tốn **8.1 s / 3.0 MiB** mỗi nhánh — nhìn thấy trọn vẹn `main`
  cộng thay đổi cục bộ của nhánh, đồng thời hoàn toàn ẩn với các agent khác và `main`.

</details>

Hướng dẫn: [Layer-Lens](https://remgraph.xyz/vi/docs/guide/layer-lens) · Schema:
[Data Model](https://remgraph.xyz/docs/dev/data-model#layered-storage) · Cờ CLI:
[CLI Reference](https://remgraph.xyz/docs/reference/cli#rem-graph-init---parent--child-layers-of-one-index)

---

## Terms: kết nối ngôn ngữ đội ngũ với tên symbol trong code <a href="https://remgraph.xyz/vi/search"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/search%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Khám phá Terms Gate trên remgraph.xyz" /></a>

Ticket, spec và tin nhắn Slack thường viết `"sign up"`, `"payment slip"` hay
`"ansi escape stripping"`, trong khi codebase lại đặt tên `EnrollmentController.create`,
`ReceiptService` và `strip_ansi`. Một **term** nối ngôn ngữ nghiệp vụ của đội ngũ tới đúng code
symbol chỉ trong một dòng để `explore` và `semantic` đáp trúng điểm neo ngay lần đầu — không cần
gọi LLM.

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

### Độ chính xác đo kiểm trên monorepo production 39,451 file

| Tập truy vấn (84 term, 328 truy vấn)                   | RemGraph (không có terms) | RemGraph (có terms) | `sunerpy/codegraph-rust` |
| :----------------------------------------------------- | ------------------------: | ------------------: | -----------------------: |
| Cụm từ đội ngũ đã khai báo (`explore` hit)             |                     17.3% |           **96.4%** |                      10% |
| Cụm từ đội ngũ đã khai báo (`semantic` top-5 hit)      |                      4.2% |           **71.4%** |                        – |
| Cụm từ flow kiểm chứng ngoài không có term (`explore`) |                 **23.7%** |           **23.7%** |                       7% |
| 60 commit task (plain-English anchor recall)           |                 **57.7%** |           **57.7%** |                       7% |

- **Không làm nhiễu các truy vấn chưa ánh xạ:** Tập cụm từ ngoài vẫn giữ nguyên **23.7%** — Terms
  Gate chỉ kích hoạt khi gặp cụm từ đã khai báo, sau đó bàn giao cho BM25/FTS5, mô hình tĩnh thuần
  CPU **32 MB** `minishlab/potion-code-16M-v2` (tùy chọn) và bước duyệt Tree-sitter graph chính xác.
- **Đa ngôn ngữ & hỗ trợ không dấu:** Khi bật `[terms] ignore_diacritics = true`, `cafe` khớp với
  `café` và tiếng Việt không dấu khớp với cụm từ có dấu. Cơ chế khớp hoạt động trên từng từ trọn vẹn
  (không tách từ tự động cho tiếng Trung hoặc tiếng Nhật viết liền không khoảng trắng).
- **Kiểm tra trên CI, không lo lệch mã:** Chạy `rem-graph terms check -p .` trong CI để báo lỗi rõ
  ràng mỗi khi symbol được ánh xạ bị đổi tên hoặc xóa (`rem-graph terms guide` để xem quy ước viết).
  Có thể tắt embedding bất cứ lúc nào qua `REM_GRAPH_SEMANTIC=0` hoặc `REM_GRAPH_NO_MODEL=1`.

Hướng dẫn: [Project Terms](https://remgraph.xyz/vi/docs/guide/terms) · Phương pháp benchmark:
[Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison)

---

## Flows: giữ mọi thay đổi đi đúng luồng nghiệp vụ thật <a href="https://remgraph.xyz/vi/docs/guide/flows"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/guide/flows%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Đọc hướng dẫn Business Flows trên remgraph.xyz" /></a>

Call graph tĩnh luôn dừng lại tại các ranh giới runtime: event bus, queue, interface tiêm phụ thuộc
(DI), màn hình UI, file cấu hình và e2e test. Một **business flow** khai báo các mốc liên kết đó một
lần kèm các guardrail `note` ngay đúng chỗ mà contributor hoặc coding agent rất dễ tự viết thêm một
nhánh xử lý song song.

> **Flows vs. Terms:** Một **term** trả lời _"cụm từ nghiệp vụ này chỉ tới symbol nào?"_ và mở rộng
> recall khi tìm kiếm. Một **flow** trả lời _"còn phần nào khác thuộc về hành vi này?"_ khi đã khớp
> symbol hoặc cụm từ flow — `phrases` của flow chỉ điều khiển hiển thị flow, không bao giờ làm thay
> đổi search recall.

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

- **Tự động nổi bật guardrail:** Khi khớp một cụm nhiều từ, `explore` mở đầu bằng mục
  `### Flows this question names` (gồm các bước, `path:line`, `via` và `note`) ngay trước phần mã
  nguồn. `node` và `impact` hiển thị badge từng bước; `flows show <id>` và `rem_graph_flow` xem đầy
  đủ hoặc khung gọn `--outline`.
- **Review theo diff & kiểm tra CI không lệch:** Khởi tạo nháp từ bất kỳ entry symbol nào với
  `rem-graph flows draft <symbol> -p .`, rà soát các pipeline bị chạm tới trước khi merge bằng
  `rem-graph flows touched -p . --base origin/main`, và chặn lỗi trên CI với
  `rem-graph flows check -p .` (**55 / 55** production flow phân giải sạch trên monorepo tham
  chiếu).
- **Spec đội ngũ quản lý bằng Git:** Lưu flow trong một thư mục theo dõi bằng Git (ví dụ
  `docs/flows`) qua `[flows] dir = "docs/flows"` trong `.rem-graph/config.toml` — chỉnh sửa có hiệu
  lực ngay không cần re-sync.

Hướng dẫn: [Business Flows](https://remgraph.xyz/vi/docs/guide/flows)

---

## Agent Guard Hooks: giữ coding agent luôn đi trên graph <a href="https://remgraph.xyz/vi/hooks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/hooks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Khám phá Agent Guard Hooks trên remgraph.xyz" /></a>

Ngay cả khi đã kết nối MCP, coding agent vẫn có thói quen quay về vòng lặp `rg`/`grep` thô và đọc
trọn file gây tốn context window. `rem-graph install --target=auto --yes --init` cài đặt **ba hook
cục bộ theo project** cho **Claude Code** (`.claude/`), **Antigravity** (`.agents/`), **Codex**
(`.codex/`) và **Cursor / Grok Build** (`.cursor/`) — hoàn toàn không đụng tới cấu hình global của
người dùng:

| Hook                      | Trigger                                              | Cơ chế kiểm soát                                                                                                                                                                                              |
| :------------------------ | :--------------------------------------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **`search-method-guard`** | `PreToolUse` (`Bash`, `Grep`, `explore`, `semantic`) | Điều hướng các lệnh `rg`/`grep` mang tính cấu trúc trên code đã index sang `rem_graph_search`/`node`/`callers`, chặn việc dùng sai `explore` cho một symbol đơn, và ép `maxSnippetLines: 0` trên `semantic`.  |
| **`large-read-guard`**    | `PreToolUse` (`Read`, `read_file`, `view_file`)      | Giới hạn các lần đọc vượt quá **250 dòng** hoặc **25,000 ký tự** xuống lát cắt **200 dòng**; với file Markdown (`.md`) lớn, tự chạy `rem-graph node <path> --symbols-only --strict` và nhúng mục lục heading. |
| **`ponytail`**            | `SessionStart`, `UserPromptSubmit`, `SubagentStart`  | Kỷ luật minimal-diff tích hợp sẵn (`lite`, mặc định `full`, `ultra`; gõ `stop ponytail` để tạm tắt), tự khử trùng lặp nếu bạn đã cài Ponytail ở mức global.                                                   |

Truyền `--no-hooks` để bỏ qua bước cài hook, hoặc gỡ bỏ sạch sẽ bằng
`rem-graph uninstall --target=auto --yes`. Hướng dẫn:
[Agent Guard Hooks](https://remgraph.xyz/vi/docs/guide/hooks).

---

## RemGraph Viewer UI: trực quan hóa codebase ngay trên máy <a href="https://remgraph.xyz/vi/viewer"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/viewer%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Khám phá RemGraph Viewer UI trên remgraph.xyz" /></a>

Trực quan hóa bất kỳ repo nào đã index — của chính bạn hoặc một repo mới tiếp nhận — ngay từ
`.rem-graph/` trên trình duyệt. Toàn bộ gói Svelte được nhúng sẵn trong binary `rem-graph` và chỉ
phục vụ trên loopback (`127.0.0.1:4747`) kèm xác thực `Host` và `Origin` trên mọi request.

```bash
REM_GRAPH_UI=1 rem-graph ui                # mở trình xem cục bộ tại 127.0.0.1:4747
REM_GRAPH_UI=1 rem-graph ui --no-open      # in URL mà không tự mở trình duyệt
REM_GRAPH_UI=1 rem-graph ui --read-only    # tắt mọi thao tác ghi đĩa (trails, flows, terms)
```

| Thứ tự | View                        | Route                   | Nội dung kiểm tra                                                                                                                                          |
| :----: | :-------------------------- | :---------------------- | :--------------------------------------------------------------------------------------------------------------------------------------------------------- |
|   1    | **Start**                   | `#/`                    | Thành phần index, các symbol có fan-in cao, entry point, phân bố ngôn ngữ và tóm tắt trực tiếp cho Flows, Terms, Layer-Lens cùng các reading trail đã lưu. |
|   2    | **Symbol & Type Hierarchy** | `#/symbol`              | Trình đọc ba khung: callers bên trái, mã nguồn nguyên văn kèm liên kết call-site ở gutter giữa, callees + blast radius 3-hop bên phải.                     |
|   3    | **Execution Flow**          | `#/flow`                | Chuỗi lời gọi có hướng A → B kèm tín hiệu độ tin cậy, các bước nhảy biên tổng hợp và tìm đường đi tức thì bằng `Ctrl+K / ⌘K`.                              |
|   4    | **Architecture Map**        | `#/architecture`        | Bản đồ module phân tầng phụ thuộc kèm vòng lặp phụ thuộc ở mức file, số cạnh liên module và xuất SVG / PNG một chạm.                                       |
|   5    | **Business Flows**          | `#/flows`               | Các pipeline end-to-end đã khai báo nhóm theo vai trò (`confirmed` vs `hypothetical`) kèm guardrail `via` và `note`.                                       |
|   6    | **Query Terms**             | `#/terms`               | Kiểm tra tương tác `.rem-graph/terms.json`, kết quả BM25 + semantic rerank và nguồn gốc khớp từ.                                                           |
|   7    | **Layer-Lens**              | `#/layers`              | Các root layer và child layer của worktree đang hoạt động, parent pin, trạng thái cô lập nhánh và dung lượng delta.                                        |
|   8    | **Dead Code & File**        | `#/dead-code`, `#/file` | Kiểm toán symbol không được tham chiếu kèm bộ loại trừ tường minh, trình đọc file nguyên văn và reading trail đã lưu (`.rem-graph/ui/trails/`).            |

Hướng dẫn: [Browser Viewer](https://remgraph.xyz/vi/docs/guide/viewer) · Tài liệu tham chiếu:
[Viewer UI Reference](https://remgraph.xyz/docs/reference/ui)

---

## Shared daemon: tối ưu cho laptop chạy nhiều agent <a href="https://remgraph.xyz/vi/docs/guide/keeping-current"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/guide/keeping-current%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Đọc hướng dẫn Giữ index luôn mới trên remgraph.xyz" /></a>

Thay vì khóa chặt một cơ sở dữ liệu nhúng vào một client duy nhất, RemGraph chạy **một shared local
daemon** cho mỗi index (hoặc mỗi vùng trong kho lưu trữ phân tầng). Daemon điều phối file watching
trực tiếp, incremental sync (**0.65 s** no-op, **1.9 s** khi sửa 1 file, **70–525 MiB** peak RAM),
query cache luôn ấm và bảng embedding 32 MB dưới một writer được khóa ở mức hệ điều hành.

Ba tùy chọn trong `.rem-graph/config.toml` hỗ trợ hot-reload không cần khởi động lại:

```toml
[daemon]
share_queries = true      # định tuyến mọi phiên MCP vào một daemon ấm; false: đọc trực tiếp
memory_limit_mb = 1536    # thoát sạch để trả lại RAM khi vượt ngưỡng; 0 để tắt
log_retention_days = 7    # tự dọn log cũ hơn N ngày trong daemon.log; 0 để giữ toàn bộ
```

- **Chạy song song nhiều IDE & agent (`share_queries`):** Giữ Claude Code, Cursor, Zed, Codex và CLI
  cùng kết nối một lúc mà chỉ nạp cache và bảng embedding đúng một lần vào RAM.
- **Ổn định cả ngày trên laptop (`memory_limit_mb`):** Sau những lần pull hoặc rebase lớn, daemon tự
  thoát sạch để trả RAM trong khi các phiên MCP đang mở vẫn trả lời truy vấn đọc ngay trong tiến
  trình với **0 tool call bị rớt**.
- **Hub `main` chạy không cần trông coi (`log_retention_days`):** `daemon.log` tự cắt tỉa khi khởi
  động và mỗi 24 giờ. Với CI job không trạng thái, đặt `REM_GRAPH_NO_DAEMON=1`; dọn lock cũ an toàn
  bằng `rem-graph unlock .`.

Hướng dẫn: [Giữ index luôn mới](https://remgraph.xyz/vi/docs/guide/keeping-current)

---

## Benchmarks <a href="https://remgraph.xyz/vi/benchmarks"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/benchmarks%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Xem Benchmark tương tác trên remgraph.xyz" /></a>

Đo kiểm trên Apple M4 Pro (12 nhân, 48 GB RAM) qua **4 kho mã mở** (`fd`, `express`, `tokio` 93K
LOC, `microsoft/TypeScript` 424K LOC) và một **monorepo doanh nghiệp nội bộ 2.49M LOC** (11,842 file
mã nguồn, 273K node, 842K cạnh — chưa xuất hiện trong dữ liệu pre-train), đối chiếu với `no-mcp`
(`glob` + `rg` + `read`), **CodeGraph TS** ([colbymchenry/codegraph](https://github.com/colbymchenry/codegraph),
`v1.6.7`), **CodeGraph Rust** ([sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust),
`v0.57.1`) và **Jakedismo** ([Jakedismo/codegraph-rust](https://github.com/Jakedismo/codegraph-rust),
`1.0.0`).

### 1. Hiệu quả Token AI Agent thực tế (`o200k_base`, sandbox MCP cách ly, 0 rò rỉ tool)

| Bộ benchmark                                                              | Chỉ số                         | [![RemGraph](https://img.shields.io/badge/RemGraph-047857?style=flat-square)](https://remgraph.xyz/vi/benchmarks) |  `no-mcp` (`rg`+`read`)  |  CodeGraph TS (`v1.6.7`)  | CodeGraph Rust (`v0.57.1`) |
| :------------------------------------------------------------------------ | :----------------------------- | :---------------------------------------------------------------------------------------------------------------: | :----------------------: | :-----------------------: | :------------------------: |
| **Monorepo nội bộ (2.49M LOC)**<br>_9 tác vụ: 3 Code · 3 Domain · 3 Flow_ | **Tỉ lệ đạt**                  |                                                     **9 / 9**                                                     |          8 / 9           |           6 / 9           |           9 / 9            |
|                                                                           | **Tổng API token**             |                                             **78,281** _(**−61.2%**)_                                             |         201,603          |     267,352 _(3.4×)_      |      444,907 _(5.7×)_      |
|                                                                           | **Token nội dung thực**        |                                             **34,624** _(**−80.9%**)_                                             |         181,449          |     238,621 _(6.9×)_      |     372,504 _(10.8×)_      |
|                                                                           | **3 tác vụ Business Flow**     |                                           **23,349 tok** _(**−82.3%**)_                                           |       131,957 tok        |        198,776 tok        |        273,563 tok         |
|                                                                           | **Ngữ cảnh thô (ký tự)**       |                                                     **87.1K**                                                     |     235.0K _(2.7×)_      |      440.1K _(5.1×)_      |      584.6K _(6.7×)_       |
| **`tokio` công khai (93K LOC)**<br>_9 tác vụ: 6 Code · 3 Domain_          | **Đạt / API token**            |                                                 **9/9 · 63,017**                                                  |    9/9 · **52,158**¹     |       9/9 · 80,275        |       9/9 · 119,669        |
|                                                                           | **Token nội dung / Ký tự thô** |                                             **27,663 · 45.3K ký tự**                                              |   46,465 · 40.2K ký tự   |   65,852 · 194.4K ký tự   |   81,233 · 176.2K ký tự    |
| **Rà soát mã nguồn đa file**<br>_2.49M LOC, thang 10 điểm_                | **Chất lượng / API token**     |                                     **9.5/10 · 198,937**² _(100% đường dẫn)_                                      | 7.5/10 · 232,881 _(88%)_ | 9.5/10 · 319,437 _(100%)_ |      6.5/10 · 206,747      |

_¹ Trên repo mở quen thuộc (`tokio`), `no-mcp` không tốn MCP schema (`52.2K` vs `63.0K` tổng chưa cache), nhưng RemGraph vẫn gửi **ít hơn 40.5% token nội dung thực** (`27.7K` vs `46.5K`) trong ít turn hơn (`3` vs `4`). Sang monorepo nội bộ 2.49M LOC, `no-mcp` tăng **3.87×** trong khi RemGraph chỉ tăng **1.24×**._
_² Điểm `9.5/10` ở mức `198,937` token đo trên RemGraph `v0.63` + Terms/Flows/Guard Hooks; xem chi tiết lần chạy Đợt 3 tại [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison)._

### 2. Lập chỉ mục, Độ trễ truy vấn, RAM & Năng lực

| Hạng mục                                          | [![RemGraph](https://img.shields.io/badge/RemGraph-047857?style=flat-square)](https://remgraph.xyz/vi/benchmarks) | CodeGraph TS (`v1.6.7`)            | CodeGraph Rust (`v0.57.1`)         | Jakedismo (`1.0.0`)         |
| :------------------------------------------------ | :---------------------------------------------------------------------------------------------------------------- | :--------------------------------- | :--------------------------------- | :-------------------------- |
| **Runtime & dung lượng**                          | **Rust thuần · 61.3 MiB · 7.8 ms** khởi động                                                                      | Node 22 + WASM · 233.4 MiB · 74 ms | Rust thuần · 63.0 MiB · **7.1 ms** | Rust + SurrealKV · 62.6 MiB |
| **Yêu cầu LLM / API ngoài**                       | **Không** (100% CPU cục bộ + embedding 32 MB)                                                                     | Không                              | Không                              | Có (truy vấn phụ thuộc LLM) |
| **MCP `tools/list` schema (`o200k`)**             | **1,025 tok** (5 tool) / 1,197 (6 khi có flow)                                                                    | **465 tok** (1 tool)               | 1,378 tok (4 tool)                 | 940 tok (4 tool)            |
| **Độ trễ `callers` / `impact` p50 (424K)**        | **13.7 ms / 15.9 ms** (**11–12 MiB** RSS)                                                                         | 94.8 ms / 94.7 ms (65–67 MiB)      | 125.9 ms / 128.4 ms (173 MiB)      | Phi tất định                |
| **Độ trễ `node` / `search` p50 (424K)**           | **13.1 ms / 11.9 ms**                                                                                             | 118.9 ms / 93.0 ms                 | 29.3 ms / 29.1 ms                  | –                           |
| **Độ trễ `explore` p50 (`--skeleton`)**           | **136 ms** (424K) · **18.9 ms** thư mục (2.49M)                                                                   | 511 ms (338 MiB RSS)               | 204 ms (177 MiB RSS)               | –                           |
| **Cold index — `TypeScript` (424K LOC)**          | **17.9 s** (AST) / **22.0 s** (+sem, 624 MiB)                                                                     | 86.0 s (1.84 GiB RSS)              | **14.8 s** (chỉ AST, 507 MiB)      | **Quá giờ (>180 s)**        |
| **Cold index — 2.49M LOC (Peak RAM · Thời gian)** | **1.09 GiB** · 157–195 s _(+100% semantic)_                                                                       | 5.62 GiB · **60.1 s** _(chỉ AST)_  | 1.53 GiB · 115.5 s _(chỉ AST)_     | Không hoàn thành            |
| **Incremental `sync` (424K: 1 / 10 file)**        | **60–68 ms / 6.2 s** (522 MiB)                                                                                    | 173.7 s / **Quá giờ (>180 s)**     | 185 ms / 19.4 s (1.0 GiB)          | –                           |
| **Đa worktree (`layer-lens`)**                    | **Có** (**8.1 s · +3.0 MiB**, nhỏ hơn 980×)                                                                       | Không (copy toàn bộ mỗi worktree)  | Không (copy toàn bộ mỗi worktree)  | Không                       |
| **`terms`, `flows` & Guard Hooks**                | **Có** (17% → 96% hit, kiểm tra CI, 3 hook)                                                                       | Không                              | Không                              | Không                       |
| **Độ khớp đồ thị `callers` (Jaccard)**            | **1.000** so với CodeGraph Rust (cả 4 repo mở)                                                                    | 0.498–0.942                        | 1.000 (chuẩn đối chiếu)            | –                           |

Biểu đồ tương tác & phân tách tác vụ: [remgraph.xyz/vi/benchmarks](https://remgraph.xyz/vi/benchmarks) ·
Phương pháp đầy đủ và dữ liệu gốc: [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison).

---

## Ngôn ngữ hỗ trợ <a href="https://remgraph.xyz/docs/reference/languages"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/languages%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Xem Ngôn ngữ hỗ trợ trên remgraph.xyz" /></a>

RemGraph phân tích **38 mã ngôn ngữ và template** vào chung một graph schema thống nhất:

| Nhóm                       | Ngôn ngữ & framework hỗ trợ                                                                                               |
| :------------------------- | :------------------------------------------------------------------------------------------------------------------------ |
| **Core & Systems**         | Rust · Go · C · C++ · C# · Zig · Swift · Kotlin · Java · Scala · Dart                                                     |
| **Web & Scripting**        | TypeScript · TSX · JavaScript · JSX · Python · Ruby · PHP · Lua · Elixir · OCaml · Haskell · Bash · ArkTS · Pascal · CFML |
| **Templates & Frameworks** | Vue · Svelte · Astro · HTML / Embedded Templates · Godot (`GDScript`, `.tscn`, `.tres`, `project.godot`) · Tauri IPC      |

Phân hạng hỗ trợ và quy tắc phân giải: [Supported Languages](https://remgraph.xyz/docs/reference/languages) · Trích xuất Godot:
[Godot Support](https://remgraph.xyz/docs/reference/godot).

---

## Bắt đầu nhanh <a href="https://remgraph.xyz/vi/docs/guide/quick-start"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/guide/quick-start%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Đọc Bắt đầu nhanh trên remgraph.xyz" /></a>

```bash
cd /path/to/project
rem-graph init .                                        # tạo index (files, nodes, edges)
rem-graph status .                                      # kiểm tra trạng thái gọn (-v / --json cho chi tiết)
rem-graph search "main" -p .                            # tìm symbol khớp chính xác kèm file & dòng
rem-graph explore "startup and configuration flow" -p . # mã nguồn nguyên văn + call trail + flow
REM_GRAPH_UI=1 rem-graph ui                             # mở trình xem trình duyệt cục bộ 10 view
```

Chọn đúng lệnh truy vấn tùy theo thông tin bạn đang có:

| Thông tin bạn đã biết                | Lệnh sử dụng                                            |
| :----------------------------------- | :------------------------------------------------------ |
| Tên symbol chính xác                 | `search`, `node`, `callers`, `callees`, `impact`        |
| Biết hành vi, chưa biết tên symbol   | `semantic`, sau đó đưa symbol trả về vào các lệnh graph |
| "X hoạt động thế nào" qua nhiều file | `explore` với một câu mô tả ngắn hoặc 2–4 định danh     |
| Luồng xử lý nghiệp vụ                | `flows list` · `flows show <id>` · `flows touched`      |
| Khám phá trực quan & bản đồ module   | `REM_GRAPH_UI=1 rem-graph ui`                           |

Xem danh sách đầy đủ các lệnh lifecycle, query, flows, terms và Layer-Lens tại
[CLI Reference](https://remgraph.xyz/docs/reference/cli) trong mục [Tài liệu](#tài-liệu).

---

## MCP <a href="https://remgraph.xyz/docs/reference/mcp"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/docs/reference/mcp%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Đọc MCP Reference trên remgraph.xyz" /></a>

Tự động cấu hình các coding agent được hỗ trợ chỉ bằng một lệnh:

```bash
rem-graph install --yes
rem-graph install --yes --init
rem-graph install --target=codex,claude,kiro --yes
```

Hoặc đăng ký thủ công stdio server trong bất kỳ MCP client nào:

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

- **Hỗ trợ 15+ client:** Claude Code, Cursor, Codex CLI, OpenCode, Gemini CLI, Antigravity IDE,
  Kiro, Zed, VS Code (GitHub Copilot), GitHub Copilot CLI, JetBrains IDEs, Trae, Qoder, Hermes
  Agent và Zuno.
- **Sẵn sàng ngay từ prompt đầu tiên:** Tôn trọng `CLAUDE_CONFIG_DIR` và `CODEX_HOME`, tự thiết lập
  `alwaysLoad: true` cho Claude Code và `deferTools: "never"` cho Copilot CLI.
- **Đa project & chuẩn MCP hiện đại:** Xác định project qua `projectPath`, client roots hoặc nhận
  workspace trên một shared daemon cho từng project; đàm phán phiên bản giao thức từ `2024-11-05`
  đến stateless `2026-07-28`. Tùy chỉnh tập tool cung cấp qua `REM_GRAPH_MCP_TOOLS`
  ([MCP Reference](https://remgraph.xyz/docs/reference/mcp)).

---

## Agents và IDE <a href="https://remgraph.xyz/vi/docs/guide/agents"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/guide/agents%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Đọc hướng dẫn Agents trên remgraph.xyz" /></a>

Cài đặt cấu hình MCP cục bộ cho project, agent skill nhúng sẵn, hướng dẫn gốc (`AGENTS.md` và
`CLAUDE.md`) và cả ba [Agent Guard Hooks](#agent-guard-hooks-giữ-coding-agent-luôn-đi-trên-graph) cho
các client được phát hiện (**Claude Code**, **Antigravity**, **Codex**, **Cursor / Grok Build**)
đồng thời khởi tạo index trong một bước (`rem-graph install` chỉ tác động trong phạm vi project,
không bao giờ sửa cấu hình user-wide):

```bash
rem-graph install --target=auto --yes --init
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init
rem-graph init --target=kiro .
rem-graph init --target=zed .
```

Gỡ bỏ toàn bộ thiết lập project bằng `rem-graph uninstall --target=auto --yes`.

<details>
<summary>Quy trình cài đặt từng bước dành cho AI agent</summary>

1. **Kiểm tra hoặc cài binary:** chạy `rem-graph --version` (và `node --version` cho hooks). Nếu
   chưa có `rem-graph`, chạy
   `curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh`
   (macOS/Linux) hoặc
   `irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex`
   (Windows).
2. **Chạy thiết lập project một bước từ thư mục gốc repo:**
   `rem-graph install --target=auto --yes --init` (hoặc chỉ định rõ
   `--target=claude,antigravity,codex,grok-build`).
3. **Xác minh mọi thành phần đã sẵn sàng:**
   - Index: `rem-graph status .` in ra `OK (...)` (thêm `-v` hoặc `--json` để xem đầy đủ thống kê;
     read guard và search guard kích hoạt ngay khi `.rem-graph/rem-graph.db` hoặc
     `.rem-graph/layer.json` tồn tại).
   - Skill: `rem-graph skill status` hiển thị `current`.
   - Hooks: kiểm tra `.claude/settings.json` (Claude Code), `.agents/hooks.json` (Antigravity),
     `.codex/hooks.json` (Codex) hoặc `.cursor/hooks.json` (Cursor / Grok Build).
   - Tài liệu gốc: xác nhận `<project>/AGENTS.md` và `<project>/CLAUDE.md` có khối
     `<!-- REM_GRAPH_START -->` … `<!-- REM_GRAPH_END -->`.
4. **Kích hoạt riêng theo từng client:**
   - **Codex:** tin cậy project và chạy `/hooks` bên trong Codex để phê duyệt `.codex/hooks.json`.
   - **Antigravity:** đảm bảo `rem-graph` (`command: "rem-graph"`, `args: ["serve", "--mcp"]`, không
     có trường `type`) được đăng ký một lần trong `~/.gemini/config/mcp_config.json` (MCP của
     Antigravity là global-only; `.agents/skills/` và `.agents/hooks.json` cục bộ đã được cài sẵn).
   - **Tất cả client:** khởi động lại agent/IDE để nạp MCP server và các hook mới.

</details>

**Phân phối plugin tùy chọn cho Claude Code:**

```text
/plugin marketplace add HungNguyenThac/rem-graph
/plugin install large-read-guard@rem-graph-tools
/reload-plugins
```

**Quản lý agent skill nhúng sẵn sau khi nâng cấp:**

```bash
rem-graph skill install --yes
rem-graph skill status
rem-graph skill update --dry-run --diff
```

<details>
<summary>Playbook gọn cho coding agent</summary>

1. Chạy `rem-graph status <project>` trước khi tìm hiểu code (chỉ thêm `-v` hoặc `--json` khi cần
   thống kê đầy đủ hoặc đầu ra cho máy đọc).
2. Bắt đầu từ phạm vi hẹp: `rem_graph_node` đọc một tên đã biết kèm trail; `rem_graph_search` tìm
   theo tên một phần và `rem_graph_semantic` tìm khi chưa biết tên.
3. Dùng `rem_graph_explore` cho call path, câu hỏi kiến trúc hoặc luồng nhiều file
   (`mode: "skeleton"` để định vị nhanh).
4. Chạy `rem_graph_impact` trước khi sửa bất kỳ shared symbol nào.
5. Khi câu trả lời mở đầu bằng `Flows this question names`, hãy mở rộng đúng các bước đó thay vì
   viết một bản cài đặt song song.
6. Khi một cụm từ nghiệp vụ bị trượt và bạn đã tìm ra symbol thật, hãy ghi cặp ánh xạ đó vào
   `.rem-graph/terms.json`.
7. Tin tưởng structural index; chỉ đọc lại những file được báo rõ là stale.
8. Dùng `rem-graph sync <project>` để cập nhật thông thường; chỉ rebuild bằng `index` khi thực sự
   cần.

</details>

Tài liệu tích hợp: [CLI Reference](https://remgraph.xyz/docs/reference/cli), [MCP Reference](https://remgraph.xyz/docs/reference/mcp) và
[`editors/zed/README.md`](../../editors/zed/README.md).

---

## Tính xác định & an toàn <a href="https://remgraph.xyz/vi/docs/privacy"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/privacy%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Đọc Quyền riêng tư & Local-First trên remgraph.xyz" /></a>

RemGraph đảm bảo node ID ổn định theo từng byte, golden fixture chuẩn hóa, tương đương SQLite
schema, thứ tự truy vấn xác định, giới hạn truy cập filesystem trong phạm vi project, Viewer UI chỉ
phục vụ qua loopback và xử lý mơ hồ theo nguyên tắc fail-closed. Incremental `sync` được kiểm chứng
liên tục đối chiếu với bản rebuild sạch từ đầu. Graph tĩnh tự nó không thể quan sát reflection,
dynamic dispatch hay event bus — hãy khai báo
[business flows](#flows-giữ-mọi-thay-đổi-đi-đúng-luồng-nghiệp-vụ-thật) để ghi nhận tường minh các
ranh giới này. Xem [Data Model](https://remgraph.xyz/docs/dev/data-model),
[Equivalence](https://remgraph.xyz/docs/dev/equivalence) và [`SECURITY.md`](../../SECURITY.md).

<details>
<summary>Tra cứu nhanh xử lý sự cố</summary>

| Triệu chứng                                             | Nguyên nhân thường gặp                                      | Cách xử lý                                                                                                                               |
| :------------------------------------------------------ | :---------------------------------------------------------- | :--------------------------------------------------------------------------------------------------------------------------------------- |
| `explore` bỏ lỡ cụm từ của đội ngũ                      | Chưa khai báo cụm từ, `terms.json` lỗi hoặc thiếu model     | Thêm [term](#terms-kết-nối-ngôn-ngữ-đội-ngũ-với-tên-symbol-trong-code); chạy `rem-graph terms check -p .` và `rem-graph status . --json` |
| Bước trong flow báo `missing`, `ambiguous` hoặc `moved` | Symbol bị đổi tên hoặc trùng tên ở nhiều file               | Chạy `rem-graph flows check -p .`, sau đó cập nhật `symbol` hoặc chỉ định `file`                                                         |
| Kết quả mở đầu bằng "edited since the last index sync"  | File đã bị chỉnh sửa sau lần sync gần nhất                  | Đọc các file được liệt kê; chạy `rem-graph sync .` nếu không có watcher đang chạy                                                        |
| Root `sync` từ chối và liệt kê các đường dẫn bị sửa     | Đang có child layer hoạt động trong khi worktree `main` bẩn | Commit hoặc stash trên `main`; các truy vấn đọc vẫn trả lời từ lần sync sạch gần nhất                                                    |
| Worktree yêu cầu `init --parent`                        | Nhánh chưa có layer được đăng ký                            | Chạy `rem-graph init <worktree> --parent <parent>`                                                                                       |
| Daemon khởi động lại sau một lần sync nặng              | RAM vượt ngưỡng `memory_limit_mb` và tự giải phóng sạch     | Tăng `memory_limit_mb` (hoặc đặt `0` để tắt); kiểm tra `daemon.log`                                                                      |
| Lock cũ còn sót lại sau sự cố crash đột ngột            | Daemon trước thoát bất thường khi đang giữ lock             | Chạy `rem-graph unlock .`                                                                                                                |

Xem thêm hướng dẫn chẩn đoán: [Troubleshooting](https://remgraph.xyz/docs/reference/troubleshooting).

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
test và đối chiếu từng byte gói Viewer UI nhúng sẵn; `make pre-ci` bổ sung đóng gói release và smoke
test. Đọc [`CONTRIBUTING.md`](../../CONTRIBUTING.md) và [`AGENTS.md`](../../AGENTS.md) trước khi mở
pull request.

## Tài liệu <a href="https://remgraph.xyz/vi/docs/"><img align="right" src="https://img.shields.io/static/v1?label=remgraph.xyz&message=/vi/docs/%20%E2%86%92&color=047857&labelColor=1e293b&style=flat-square" alt="Xem Tài liệu trên remgraph.xyz" /></a>

Tài liệu đầy đủ, hướng dẫn tương tác (EN / ZH / VI) và tài liệu kiến trúc đều đặt tại
**[remgraph.xyz/vi/docs](https://remgraph.xyz/vi/docs/)**:

| Hướng dẫn (`remgraph.xyz`)                                                                            | Tài liệu tham chiếu chuyên sâu (`remgraph.xyz`)                                                                                                                                   |
| :---------------------------------------------------------------------------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [Bắt đầu nhanh](https://remgraph.xyz/vi/docs/guide/quick-start) — index & truy vấn trong 2 phút       | [Trang chủ tài liệu](https://remgraph.xyz/vi/docs/) — bản đồ hướng dẫn & tài liệu đầy đủ                                                                                          |
| [Layer-Lens](https://remgraph.xyz/vi/docs/guide/layer-lens) — cô lập nhánh đa worktree                | [Architecture](https://remgraph.xyz/docs/dev/architecture) — kiến trúc workspace & runtime                                                                                        |
| [Project terms](https://remgraph.xyz/vi/docs/guide/terms) — ánh xạ từ vựng nghiệp vụ                  | [CLI Reference](https://remgraph.xyz/docs/reference/cli) — đầy đủ lệnh con CLI, cờ & ví dụ                                                                                        |
| [Business flows](https://remgraph.xyz/vi/docs/guide/flows) — pipeline khai báo & kiểm tra CI          | [MCP Reference](https://remgraph.xyz/docs/reference/mcp) — transport, tool & cấu hình client                                                                                      |
| [Agent Guard Hooks](https://remgraph.xyz/vi/docs/guide/hooks) — read/search guard & ponytail          | [Browser Viewer Reference](https://remgraph.xyz/docs/reference/ui) — tham chiếu RemGraph Viewer UI                                                                                |
| [Browser Viewer](https://remgraph.xyz/vi/docs/guide/viewer) — hướng dẫn UI cục bộ 10 view             | [Data Model](https://remgraph.xyz/docs/dev/data-model) — SQLite schema & lưu trữ phân tầng                                                                                        |
| [Giữ index luôn mới](https://remgraph.xyz/vi/docs/guide/keeping-current) — shared daemon & sync       | [Supported Languages](https://remgraph.xyz/docs/reference/languages) — 38 language ID & phạm vi hỗ trợ                                                                            |
| [Cấu hình](https://remgraph.xyz/vi/docs/guide/configuration) — `config.toml` & biến môi trường        | [Benchmark Comparison](https://remgraph.xyz/docs/dev/benchmark-comparison) — số liệu benchmark ba chiều                                                                           |
| [Quyền riêng tư & local-first](https://remgraph.xyz/vi/docs/privacy) — không telemetry & chạy air-gap | [Equivalence](https://remgraph.xyz/docs/dev/equivalence) · [Troubleshooting](https://remgraph.xyz/docs/reference/troubleshooting) · [`UPSTREAM.md`](../upstream-sync/UPSTREAM.md) |

## Ghi nhận

RemGraph được phát triển kế thừa từ [sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust)
(xem [`NOTICE`](../../NOTICE)). Xin chân thành cảm ơn [sunerpy](https://github.com/sunerpy) đã xây
dựng và duy trì bản cài đặt Rust ban đầu làm nền tảng cho dự án này.

## Giấy phép

MIT — xem [`LICENSE-MIT`](../../LICENSE-MIT).
