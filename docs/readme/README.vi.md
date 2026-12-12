<div align="center">

<img src="../site/public/rem-graph-logo.svg" width="52" height="52" alt="RemGraph" />

# RemGraph

**Hiểu trọn codebase trong vài mili giây — xuyên suốt mọi nhánh, bằng chính ngôn ngữ của đội ngũ bạn.**

[![CI](https://github.com/HungNguyenThac/rem-graph/actions/workflows/ci.yml/badge.svg)](https://github.com/HungNguyenThac/rem-graph/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/HungNguyenThac/rem-graph)](https://github.com/HungNguyenThac/rem-graph/releases)
[![Codecov](https://codecov.io/gh/HungNguyenThac/rem-graph/branch/main/graph/badge.svg)](https://codecov.io/gh/HungNguyenThac/rem-graph)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](../../LICENSE-MIT)

[English](../../README.md) · [简体中文](README.zh-CN.md) · [Tiếng Việt](README.vi.md)

[Vì sao chọn RemGraph](#vì-sao-chọn-remgraph) · [Layer-Lens](#layer-lens-một-index-dùng-chung-cho-mọi-nhánh-và-mọi-agent) · [Đánh giá hiệu năng](#đánh-giá-hiệu-năng) · [Cài đặt](#cài-đặt) · [Bắt đầu nhanh](#bắt-đầu-nhanh) · [MCP](#mcp) · [Tài liệu](#tài-liệu)

</div>

RemGraph gói gọn trích xuất AST bằng Tree-sitter, tìm kiếm SQLite/FTS5, duyệt đồ thị tất định, mô
hình embedding tĩnh cục bộ 32 MB, CLI và máy chủ MCP vào một binary Rust duy nhất. Không gọi LLM,
không cần API key và không có dữ liệu nào rời khỏi máy.

| **9 ms** p50                                     | **8,1 s · 3,0 MiB**                           | **17% → 96%**                                     | **70–525 MiB**                                      |
| :----------------------------------------------- | :-------------------------------------------- | :------------------------------------------------ | :-------------------------------------------------- |
| Độ trễ `callers` & `impact` (**nhanh hơn 245×**) | Tầng `git worktree` cô lập (**nhẹ hơn 980×**) | Tỉ lệ trúng `explore` theo từ vựng nhóm (`terms`) | RAM đỉnh khi `sync` tăng dần (**thấp hơn 10×–80×**) |

> [!TIP]
> **Biến nhánh `main` thành trung tâm tri thức trực tiếp cho toàn bộ hệ thống agent.**
> Với [**Layer-Lens**](#layer-lens-một-index-dùng-chung-cho-mọi-nhánh-và-mọi-agent) và daemon chia
> sẻ trên `main`, các agent kiểm chứng rủi ro, lập kế hoạch và xây dựng tài liệu luôn truy vấn đồ
> thị sạch trong **9 ms**, còn các agent lập trình song song mở tầng worktree cô lập chỉ trong
> **8,1 s / 3,0 MiB** mà không nhân bản hàng GB hay làm nhiễu `main`.

---

## Vì sao chọn RemGraph

Coding agent đốt cửa sổ ngữ cảnh vào các vòng lặp grep rời rạc, bỏ lỡ ngôn ngữ nghiệp vụ, mất dấu
tại ranh giới bất đồng bộ và làm nghẽn laptop khi nhiều `git worktree` nhân bản index nặng nề.
RemGraph chuyển cây mã nguồn thành một đồ thị tri thức cục bộ bền vững — symbol là nút, lời gọi /
import / kế thừa / kiểu là cạnh — và xây dựng bốn hệ thống thực chiến phía trên:

| Trụ cột                                                                       | Giá trị mang lại                                                                                                                                                        |
| :---------------------------------------------------------------------------- | :---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [**Layer-Lens**](#layer-lens-một-index-dùng-chung-cho-mọi-nhánh-và-mọi-agent) | Một index SQLite + vector segment mmap dùng chung trên `main`, phục vụ cả agent hệ thống lẫn tầng con cô lập **8,1 s / 3,0 MiB** cho từng git worktree.                 |
| [**Terms**](#terms-nối-ngôn-ngữ-đội-ngũ-với-tên-trong-code)                   | Ánh xạ từ vựng nghiệp vụ chỉ trong một dòng (đa ngôn ngữ, bỏ dấu tiếng Việt), nâng tỉ lệ trúng `explore` từ **17% → 96%** trên cụm từ đã khai báo.                      |
| [**Flows**](#flows-giữ-mọi-thay-đổi-đi-đúng-luồng-nghiệp-vụ-thật)             | Khai báo luồng nghiệp vụ xuyên suốt kèm ghi chú chặn trùng lặp `note`, rà soát theo diff với `flows touched` và kiểm tra CI (**55 / 55** flow sản xuất phân giải sạch). |
| [**Shared daemon**](#shared-daemon-tối-ưu-cho-laptop-chạy-nhiều-agent)        | Một tiến trình cục bộ ấm với `share_queries`, `memory_limit_mb` và `log_retention_days` nạp nóng, sync trong **70–525 MiB** RAM cùng fallback không gián đoạn.          |
| **Đồ thị lai + Embedding tĩnh 32 MB**                                         | Duyệt `callers`/`impact` tất định trong **8–9 ms** kết hợp tìm kiếm ngữ nghĩa thuần CPU `potion-code-16M-v2` (**58%** name / **63%** file recall).                      |

Mọi thứ nằm gọn trong một binary Rust tích hợp sẵn SQLite, hỗ trợ **38** định danh ngôn ngữ /
template và MCP stdio/HTTP cho hơn **15** coding agent.

---

## Layer-Lens: một index dùng chung cho mọi nhánh và mọi agent

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-layer-lens-dark.webp" />
  <img src="../site/public/rem-graph-layer-lens-light.webp" width="940" alt="Kiến trúc Layer-Lens: daemon trên main phục vụ bản chụp sạch, còn mỗi worktree dùng một tầng riêng trên cùng chỉ mục." />
</picture>
</div>

Làm việc song song bằng `git worktree` phá vỡ mô hình mỗi thư mục một index. **Layer-Lens** giải
quyết tận gốc ở tầng lưu trữ: một cơ sở dữ liệu SQLite vật lý và một file vector memory-mapped duy
nhất đặt tại `main`, còn mỗi worktree mở một **ống kính (lens)** siêu nhẹ, cô lập hoàn toàn nhìn
vào kho dùng chung đó.

```text
main                   ── tầng gốc: bản chụp sạch do main daemon phục vụ
 └─ buffer/<feature>   ── tầng tính năng dùng chung, ghim theo epoch của main
     └─ ticket/<f>/1   ── tầng delta: chỉ lưu các dòng nhánh này thay đổi (+3,0 MiB)
```

### Cơ chế vận hành

1. **Một kho vật lý kiểu MVCC duy nhất:** Các bảng nền có phiên bản (`l_nodes`, `l_edges`,
   `l_files`, `l_chunks`, …) mang bốn cột `rid`, `layer`, `born`, `died` kết hợp tombstone `hidden`
   và bảng ghim `layer_lens`. Tầng con chỉ lưu _đúng_ phần delta của nhánh mình.
2. **Ống kính SQLite theo kết nối, không viết lại truy vấn:** Khi mở bất kỳ worktree nào, RemGraph
   dựng bảng loại trừ tạm, các view tên chuẩn (`nodes`, `edges`, `files`, `chunks`) và trigger
   `INSTEAD OF`. Mọi lệnh CLI, tool MCP và truy vấn đồ thị chạy nguyên vẹn ở **10 ms** p50.
3. **Vector segment memory-mapped dùng chung:** Một file căn lề 64 byte
   (`vectors/root-<epoch>-<rev>.seg`) dùng chung giữa `main` và mọi tầng con qua mặt nạ epoch —
   không bao giờ nhân bản embedding theo từng worktree.
4. **Bảo vệ tầng gốc sạch & ghim tầng cha an toàn:** Khi tồn tại tầng con, tầng gốc chỉ sync từ
   worktree `main` sạch để thay đổi chưa commit không rò xuống dưới, trong khi lệnh đọc vẫn trả lời
   liền mạch. Sau khi rebase, chạy `rem-graph sync --reanchor` hoặc bật
   `[layers] reanchor = "auto"`.

### Luồng ứng dụng cho hệ thống agent

- **Kiểm chứng rủi ro & phân tích impact trên `main`:** Agent review chạy `callers`, `impact` và
  `flows` vào daemon `main` sạch trong **9 ms** để đo blast radius và cảnh báo thay đổi phá vỡ hợp
  đồng trước khi mở PR.
- **Lập ticket & technical spec bám sát mã nguồn trên `main`:** Agent lập kế hoạch kết hợp
  `explore`, `terms` và `flows` để gắn sẵn file chính xác, symbol cần mở rộng, flow bị ảnh hưởng và
  ràng buộc `note`.
- **Tài liệu kiến trúc & knowledge base sống trên `main`:** Agent tài liệu tự động làm mới sơ đồ
  module và tài liệu onboarding trực tiếp từ đồ thị tất định, không lệch phiên bản như wiki thủ
  công.
- **Triển khai song song nhiều ticket:** Khởi tạo đồng thời 5–10 tầng `ticket/<feature>/<id>` trong
  **8,1 s / 3,0 MiB** mỗi tầng — nhìn trọn `main` cộng phần sửa của riêng mình, cô lập tuyệt đối
  khỏi các ticket khác và `main`.

### Index riêng lẻ vs. Layer-Lens (ticket 20 file trên monorepo 39.451 file)

| Chỉ số                          | Index đầy đủ riêng | Một tầng của index chung | Ưu thế                          |
| :------------------------------ | -----------------: | -----------------------: | :------------------------------ |
| Thời gian tạo                   |              261 s |                **8,1 s** | **Nhanh hơn 32×**               |
| Dung lượng đĩa tăng thêm        |          2.949 MiB |              **3,0 MiB** | **Nhẹ hơn 980×**                |
| Bộ nhớ đỉnh khi tạo             |            1,4 GiB |              **391 MiB** | **Ít hơn 3,6× RAM**             |
| Độ trễ `callers` (p50)          |              10 ms |                **10 ms** | Không tốn chi phí view          |
| Cô lập nhánh & kế thừa tầng cha |                  – |                   **Có** | Đúng theo nhánh, ẩn khỏi `main` |

```bash
rem-graph init ~/src/app                                  # index gốc & main daemon tại main
git -C ~/src/app worktree add ../app-t1 -b ticket/f/1
rem-graph init ~/src/app-t1 --parent ~/src/app            # gắn tầng con trong ~8 s / 3 MiB
rem-graph layers ~/src/app                                # xem các nhánh, tầng cha, điểm ghim
rem-graph sync --reanchor ~/src/app-t1                    # cập nhật điểm ghim sau khi rebase
```

Chi tiết schema: [`docs/data-model.md`](../data-model.md#layered-storage) · Tham số lệnh:
[`docs/cli.md`](../cli.md#rem-graph-init---parent--child-layers-of-one-index).

---

## Terms: nối ngôn ngữ đội ngũ với tên trong code

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-terms-dark.webp" />
  <img src="../site/public/rem-graph-terms-light.webp" width="940" alt="Terms ánh xạ từ vựng của nhóm sang tên trong mã cho truy vấn explore và semantic." />
</picture>
</div>

Spec sản phẩm, Slack và ticket viết `"sign up"`, `"payment slip"` hay `"enroll a student"`, trong
khi mã nguồn đặt tên `EnrollmentService.enroll` và `ReceiptService`. Một **term** nối từ vựng nhóm
sang đúng symbol chỉ bằng một dòng JSON để `explore` và `semantic` định vị chính xác ngay lập tức:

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

| Tập truy vấn trên dự án thật (84 term, 328 truy vấn) | RemGraph (không terms) | RemGraph (có terms) | sunerpy |
| :--------------------------------------------------- | ---------------------: | ------------------: | ------: |
| Cụm từ nhóm đã khai báo (`explore`)                  |                    17% |             **96%** |     10% |
| Cụm từ nhóm đã khai báo (`semantic` top 5)           |                     4% |             **71%** |       – |
| Cụm từ flow chưa có term (`explore`)                 |                **24%** |             **24%** |      7% |

- **Hiểu đúng kết quả đo:** Mức tăng 17% → 96% đo trên các cụm từ do tác giả bộ đo ánh xạ, minh họa
  cơ chế mở rộng truy vấn thay vì mọi câu hỏi chưa khai báo. Term bổ sung tên trong mã vào tìm kiếm;
  `phrases` của flow quyết định cách hiển thị luồng chứ không thay đổi truy hồi.
- **Đa ngôn ngữ & bỏ dấu:** Với `[terms] ignore_diacritics = true`, `cafe` khớp với `café`. So khớp
  theo nguyên từ (không tự tách cụm từ trong câu tiếng Trung hoặc tiếng Nhật viết liền).
- **Tự tích lũy có CI bảo vệ:** [Skill tích hợp](../../skills/rem-graph/SKILL.md) hướng dẫn agent
  bổ sung cặp từ mới sau khi tìm ra mã, còn `rem-graph terms check -p .` báo lỗi CI ngay nếu symbol
  bị đổi tên hoặc xóa (xem quy ước qua `rem-graph terms guide`).

---

## Flows: giữ mọi thay đổi đi đúng luồng nghiệp vụ thật

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-flows-dark.webp" />
  <img src="../site/public/rem-graph-flows-light.webp" width="940" alt="Luồng đăng ký học từ controller qua xử lý nghiệp vụ và sự kiện đến giao diện và bài kiểm thử đầu cuối." />
</picture>
</div>

Đồ thị gọi hàm tĩnh dừng lại ở ranh giới runtime — event bus, hàng đợi chạy nền, interface DI, màn
hình UI và bài test e2e. Một **flow** khai báo một lần các cột mốc kết nối đó kèm ghi chú `note`
ngay tại vị trí người mới hoặc agent dễ viết thêm luồng song song:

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

- **Hiển thị ràng buộc ngay khi truy vấn:** Khớp cụm từ từ hai từ trở lên đưa các bước, `note` và
  `via` lên đầu câu trả lời `explore` (cụm một từ nêu tên luồng ở cuối); `node` và `impact` gắn nhãn
  bước, còn `flows show <id>` / `rem_graph_flow` xem toàn bộ khai báo.
- **Rà soát thay đổi theo diff:** `rem-graph flows touched -p .` liệt kê các flow liên quan đến tệp
  đã sửa; kết hợp với `impact` để kiểm tra phụ thuộc gián tiếp trước khi chọn bài kiểm thử.
- **Đặc tả kiến trúc sống được CI xác thực:** Khởi tạo bản nháp từ điểm vào qua
  `rem-graph flows draft`, xem quy ước với `rem-graph flows guide`, và chặn lệch symbol trên CI bằng
  `rem-graph flows check -p .` (**55 / 55** flow sản xuất phân giải trọn vẹn trên monorepo tham
  chiếu).

---

## Shared daemon: tối ưu cho laptop chạy nhiều agent

<div align="center">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../site/public/rem-graph-daemon-dark.webp" />
  <img src="../site/public/rem-graph-daemon-light.webp" width="940" alt="Kiến trúc Shared Daemon của RemGraph: nhiều client MCP, IDE và phiên CLI dùng chung một daemon cục bộ ấm được điều khiển nạp nóng qua share_queries, memory_limit_mb và log_retention_days với cơ chế fallback không gián đoạn." />
</picture>
</div>

Thay vì khóa cơ sở dữ liệu nhúng cho một client duy nhất, RemGraph chạy **một shared daemon cục bộ
duy nhất** cho mỗi index (hoặc mỗi region trong kho phân tầng), điều phối file watcher, sync tăng
dần (**0,65 s** khi không đổi, **1,9 s** khi sửa 1 file, **70–525 MiB** RAM đỉnh), bộ nhớ đệm truy
vấn ấm và bảng embedding 32 MB dưới một khóa ghi hệ điều hành.

Ba thiết lập nạp nóng trong `config.toml` có hiệu lực ngay mà không cần khởi động lại:

```toml
[daemon]
share_queries = true      # định tuyến mọi phiên MCP về một daemon ấm; false: mỗi phiên tự đọc
memory_limit_mb = 1536    # thoát sạch để trả RAM về HĐH khi vượt ngưỡng này; 0 là tắt giới hạn
log_retention_days = 7    # tự động xóa log daemon.log cũ hơn N ngày; 0 là giữ toàn bộ
```

- **Chạy đồng thời nhiều IDE & agent (`share_queries`):** Kết nối Claude Code, Cursor, Zed, Codex và
  CLI cùng lúc vào một kho mã nguồn mà chỉ nạp cache và bảng embedding một lần trong RAM.
- **Ổn định cả ngày dài trên laptop (`memory_limit_mb`):** Các đợt pull lớn hoặc rebase không giữ
  hàng GB RAM vĩnh viễn — khi vượt ngưỡng, daemon thoát sạch trả RAM về HĐH trong khi các phiên MCP
  đang mở tự động đọc trực tiếp trong tiến trình với **0 yêu cầu bị rơi**.
- **Vận hành trung tâm `main` dài ngày (`log_retention_days`):** Chạy daemon trên `main` liên tục
  nhiều tuần trong khi `daemon.log` tự cắt tỉa mỗi lần khởi động và mỗi 24 giờ.

Với pipeline CI không trạng thái, đặt `REM_GRAPH_NO_DAEMON=1`. Nếu máy sập đột ngột để lại khóa cũ,
gỡ an toàn bằng `rem-graph unlock .`.

---

## Đánh giá hiệu năng

Đối chiếu trên cùng monorepo sản xuất **39.451 file** (**20.039** file mã nguồn được index, **362
nghìn** nút, **1,08 triệu** cạnh) với hai công cụ code-graph mã nguồn mở khác viết bằng Rust:

| Năng lực                                   | **RemGraph**                                                      | **[sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust)** | **[Jakedismo/codegraph-rust](https://github.com/Jakedismo/codegraph-rust)** |
| :----------------------------------------- | :---------------------------------------------------------------- | :---------------------------------------------------------------------- | :-------------------------------------------------------------------------- |
| Kiến trúc                                  | Đồ thị tất định + embedding tĩnh 32 MB + lưu trữ phân tầng        | Đồ thị tất định, không có mô hình ngữ nghĩa                             | Đồ thị SurrealDB + embedding + agent LLM                                    |
| Cần LLM / API ngoài                        | **Không** (100% cục bộ, thuần CPU)                                | Không                                                                   | Có (Ollama, OpenAI, Anthropic, …)                                           |
| Truy cập đồng thời nhiều agent             | **Có** (shared daemon ấm + WAL + fallback)                        | CLI đơn tiến trình / bộ đọc rời                                         | Kho nhúng khóa một client mỗi lúc                                           |
| Index nhiều worktree (`layer-lens`)        | **Có** (**8,1 s · 3,0 MiB** mỗi ticket; hub `main` sạch)          | Không (sao chép toàn bộ)                                                | Không                                                                       |
| Độ trễ `callers` / `impact` (p50 / p95)    | **9 ms / 23–26 ms** (**nhanh hơn 245×**)                          | 2,2 s / 25,6 s                                                          | Không tất định (phụ thuộc LLM)                                              |
| Độ trễ `search` / `node` / `callees` (p50) | **8–9 ms** (**nhanh hơn 25×**)                                    | 215 ms                                                                  | –                                                                           |
| Độ trễ `explore` (p50)                     | **239 ms** (`72 ms` locate)                                       | 1,8 s                                                                   | –                                                                           |
| Định vị ngôn ngữ tự nhiên (name / file)    | **58% / 63%** (**82%** trúng ≥1 file đích)                        | 7% / 4% (5% trúng)                                                      | Cần nhà cung cấp LLM                                                        |
| Từ vựng dự án (`terms`)                    | **Có** (**17% → 96%** trên cụm khai báo)                          | Không (10%)                                                             | Không                                                                       |
| Luồng nghiệp vụ (`flows`)                  | **Có** (`touched`, `check`, `draft`; 55/55 xác thực)              | Không                                                                   | Không                                                                       |
| `sync` tăng dần (0 / 1 / 50 file)          | **0,65 s / 1,9 s / 12,9 s**                                       | 3,3 s / 7,7 s / 28,7 s                                                  | –                                                                           |
| RAM đỉnh khi sync                          | **70–525 MiB** (**thấp hơn 10×–80×**)                             | 5,5–5,7 GiB                                                             | –                                                                           |
| Index nguội đầy đủ (20.039 file)           | **223 s** wall / **477 s** CPU (**1,5 GiB** RSS)                  | 231 s wall / 924 s CPU (1,9 GiB RSS)                                    | Chưa xong sau 70 phút                                                       |
| Điều khiển daemon (`config.toml`)          | **Có** (`share_queries`, `memory_limit_mb`, `log_retention_days`) | Không                                                                   | Không                                                                       |

Ở lớp đồ thị caller tất định, RemGraph khớp chính xác từng symbol với `sunerpy/codegraph-rust`
(Jaccard **1,000** trên cả 57 tập caller và hit@1 **0,88**), đồng thời nhanh hơn tới **245×**, giảm
gần một nửa CPU khi index nguội và dùng ít RAM hơn **10×–80×** lúc sync. Xem phương pháp và số liệu
chi tiết tại [`docs/benchmark-comparison.md`](../benchmark-comparison.md).

---

## Ngôn ngữ hỗ trợ

RemGraph phân tích **38 định danh ngôn ngữ mã nguồn và template** (29 ngôn ngữ AST/call-graph bậc 1,
template nhúng và cạnh framework cho Godot, Tauri, hệ sinh thái JS/TS/Python) vào một schema thống
nhất:

TypeScript · TSX · JavaScript · JSX · Rust · Python · Go · Java · C++ · C · C# · Swift · Kotlin ·
Scala · Dart · Ruby · PHP · Lua · Zig · Elixir · OCaml · Haskell · Bash · Vue · Svelte · Astro ·
HTML/Embedded Templates · Godot (`GDScript`, `.tscn`, `.tres`, `project.godot`) · Tauri IPC ·
ArkTS · Pascal · CFML

Chi tiết phân bậc và quy tắc phân giải: [`docs/languages.md`](../languages.md).

---

## Cài đặt

### Trình cài đặt phát hành có kiểm chứng

Tự động chọn gói phù hợp nền tảng, xác thực checksum SHA-256 theo `SHA256SUMS` và cài đặt binary
`rem-graph`:

```sh
# Linux / macOS
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

```powershell
# Windows PowerShell 5.1+
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

Trình cài đặt đồng thời tải bảng embedding tĩnh **32 MB** `potion-code-16M-v2` (ghim theo revision
và SHA-256) phục vụ tìm kiếm ngữ nghĩa ngoại tuyến trên CPU. Đặt `REM_GRAPH_NO_MODEL=1` để bỏ qua
hoặc `REM_GRAPH_MODEL_PATH` để đổi vị trí lưu
([chi tiết](../site/en/guide/install.md#the-semantic-search-model)).

### Build từ Git

SQLite đã được tích hợp sẵn:

```bash
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
# hoặc từ mã nguồn cục bộ:
cargo install --locked --path crates/rem-graph-cli
```

<details>
<summary>Ghim phiên bản, bản dựng sẵn &amp; xác thực chứng thư build</summary>

Ghim phiên bản phát hành cụ thể:

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.sh \
  | REM_GRAPH_VERSION=vX.Y.Z sh
```

```powershell
$env:REM_GRAPH_VERSION = "vX.Y.Z"
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.ps1 | iex
```

Bản dựng sẵn trên GitHub Releases (Linux musl tĩnh liên kết `mimalloc`; bản dựng gốc cho macOS và
Windows):

| Nền tảng            | Target                       | Định dạng |
| :------------------ | :--------------------------- | :-------- |
| Linux x86_64        | `x86_64-unknown-linux-musl`  | `.tar.gz` |
| Linux ARM64         | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS Intel         | `x86_64-apple-darwin`        | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin`       | `.tar.gz` |
| Windows x86_64      | `x86_64-pc-windows-msvc`     | `.zip`    |
| Windows ARM64       | `aarch64-pc-windows-msvc`    | `.zip`    |

Xác thực chứng thư build qua GitHub CLI:

```bash
gh attestation verify rem-graph-X.Y.Z-x86_64-unknown-linux-musl.tar.gz \
  --repo HungNguyenThac/rem-graph \
  --signer-workflow HungNguyenThac/rem-graph/.github/workflows/release.yml \
  --deny-self-hosted-runners
```

</details>

---

## Bắt đầu nhanh

```bash
cd /path/to/project
rem-graph init .                                        # dựng index (files, nodes, edges)
rem-graph status .                                      # kiểm tra gọn sức khỏe & pending (-v / --json để xem chi tiết)
rem-graph search "main" -p .                            # các symbol trùng tên kèm file & dòng
rem-graph explore "startup and configuration flow" -p . # mã nguồn nguyên văn + đường gọi + flow
```

Chọn đúng lệnh theo thông tin bạn đang có:

| Bạn đang biết                       | Lệnh nên dùng                                       |
| :---------------------------------- | :-------------------------------------------------- |
| Tên symbol chính xác                | `search`, `node`, `callers`, `callees`, `impact`    |
| Hành vi, chưa nhớ tên symbol        | `semantic`, rồi đưa symbol trả về sang lệnh đồ thị  |
| "Tính năng X chạy qua các file nào" | `explore` kèm một câu mô tả ngắn hoặc 2–4 định danh |
| Luồng nghiệp vụ của hệ thống        | `flows list` · `flows show <id>` · `flows touched`  |

---

## CLI

Lệnh vòng đời (`init`, `sync`, `index`, `status`, `layers`) nhận đường dẫn vị trí; lệnh nghiên cứu
nhận truy vấn hoặc symbol kèm `-p/--path`:

```bash
# Vòng đời index
rem-graph status .                 # kiểm tra gọn sức khỏe & pending (-v / --json để xem đầy đủ)
rem-graph sync .
rem-graph index .                  # dựng lại toàn bộ index sạch
rem-graph unlock .                 # gỡ khóa cũ sau khi máy tắt đột ngột

# Khám phá & kiểm tra symbol
rem-graph search "symbol" -p .     # bí danh: query
rem-graph explore "area or flow" -p .
rem-graph semantic "what the code does" -p .
rem-graph node "symbol-or-id" -p .
rem-graph files -p . --format tree

# Quan hệ đồ thị & phạm vi ảnh hưởng
rem-graph callers "symbol" -p .
rem-graph callees "symbol" -p .
rem-graph impact "symbol" -p .

# Từ vựng, luồng nghiệp vụ & layer-lens
rem-graph terms check -p .
rem-graph flows touched -p .
rem-graph layers .

# Máy chủ
rem-graph serve --mcp --path .
rem-graph serve --http --path .
rem-graph mcp list
rem-graph http list
```

Tham chiếu đầy đủ: [`docs/cli.md`](../cli.md).

---

## MCP

Cấu hình tự động cho các coding agent được hỗ trợ chỉ trong một lệnh:

```bash
rem-graph install --yes
rem-graph install --yes --init
rem-graph install --target=codex,claude,kiro --yes
```

Hoặc đăng ký máy chủ stdio thủ công trong bất kỳ MCP client nào:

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

- **Hơn 15 client được hỗ trợ:** Claude Code, Cursor, Codex CLI, OpenCode, Gemini CLI, Antigravity
  IDE, Kiro, Zed, VS Code (GitHub Copilot), GitHub Copilot CLI, JetBrains IDEs, Trae, Qoder, Hermes
  Agent và Zuno.
- **Sẵn sàng ngay từ prompt đầu tiên:** Hỗ trợ `CLAUDE_CONFIG_DIR` và `CODEX_HOME`, đặt sẵn
  `alwaysLoad: true` cho Claude Code và `deferTools: "never"` cho Copilot CLI.
- **Đa dự án & chuẩn MCP mới:** Định tuyến theo `projectPath`, client roots hoặc thư mục làm việc
  qua một shared daemon mỗi dự án; đàm phán giao thức từ `2024-11-05` đến chuẩn không trạng thái
  `2026-07-28`. Tùy biến bộ công cụ qua `REM_GRAPH_MCP_TOOLS` ([`docs/mcp.md`](../mcp.md)).

---

## Agents và IDE

Cài cấu hình MCP theo dự án, skill tích hợp sẵn, cập nhật `AGENTS.md` + `CLAUDE.md` ở root, cài mặc
định 3 hook (`search-method-guard`, `large-read-guard`, và `ponytail` self-contained tự chống trùng
với bản global) cho các agent được hỗ trợ (**Claude Code**, **Antigravity**, **Codex**, **Cursor /
Grok Build**), đồng thời khởi tạo index trong 1 lệnh (`rem-graph install` chỉ ghi trong dự án, không
đụng config global; thêm `--no-hooks` để bỏ qua hooks):

```bash
rem-graph install --target=auto --yes --init
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init
rem-graph init --target=kiro .
rem-graph init --target=zed .
```

Gỡ cấu hình dự án bằng `rem-graph uninstall --target=auto --yes`.

<details>
<summary>Quy trình từng bước cho AI agent tự cài đặt RemGraph</summary>

1. **Kiểm tra / cài binary:** chạy `rem-graph --version` (và `node --version` để chạy hooks). Nếu
   chưa có `rem-graph`, cài bằng
   `curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh`
   (macOS/Linux) hoặc
   `irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex`
   (Windows).
2. **Chạy cài đặt một bước tại thư mục gốc repo:**
   `rem-graph install --target=auto --yes --init` (hoặc chỉ định rõ
   `--target=claude,antigravity,codex,grok-build`).
3. **Kiểm tra kết quả sau khi cài:**
   - Index: chạy `rem-graph status .`, đảm bảo in `OK (...)` (thêm `-v` hoặc `--json` để xem đầy
     đủ thống kê; các guard hook chỉ chặn khi đã có `.rem-graph/rem-graph.db` hoặc
     `.rem-graph/layer.json`).
   - Skill: chạy `rem-graph skill status`, đảm bảo trạng thái `current`.
   - Hooks: kiểm tra `.claude/settings.json` (Claude Code), `.agents/hooks.json` (Antigravity),
     `.codex/hooks.json` (Codex), hoặc `.cursor/hooks.json` (Cursor / Grok Build).
   - File hướng dẫn ở root: kiểm tra `<project>/AGENTS.md` và `<project>/CLAUDE.md` đều có khối
     `<!-- REM_GRAPH_START -->` … `<!-- REM_GRAPH_END -->`.
4. **Kích hoạt riêng theo từng client:**
   - **Codex:** trust project và chạy `/hooks` trong Codex để duyệt `.codex/hooks.json`.
   - **Antigravity:** đảm bảo `rem-graph` (`command: "rem-graph"`, `args: ["serve", "--mcp"]`, không
     có trường `type`) đã được đăng ký 1 lần trong `~/.gemini/config/mcp_config.json` (MCP của
     Antigravity là global-only; `.agents/skills/` và `.agents/hooks.json` ở dự án đã được cài sẵn).
   - **Mọi client:** khởi động lại phiên agent/IDE để nạp MCP và hooks mới.

</details>

Quản lý riêng skill tích hợp sẵn sau khi nâng cấp:

```bash
rem-graph skill install --yes
rem-graph skill status
rem-graph skill update --dry-run --diff
```

<details>
<summary>Hướng dẫn ngắn gọn cho coding agent</summary>

1. Chạy `rem-graph status <project>` trước khi tìm hiểu mã nguồn (chỉ thêm `-v` hoặc `--json` khi
   cần thống kê đầy đủ hoặc đọc field JSON).
2. Dùng `rem_graph_explore` đầu tiên cho câu hỏi kiến trúc, sửa lỗi hoặc luồng nhiều file.
3. Dùng `rem_graph_search` để định vị tên và `rem_graph_node` để đọc định nghĩa kèm caller/callee.
4. Chạy `rem_graph_impact` trước khi sửa symbol dùng chung.
5. Khi câu trả lời mở đầu bằng `Flows this question names`, mở rộng đúng các bước đó thay vì viết
   luồng song song.
6. Khi cụm từ nghiệp vụ chưa khớp rồi tìm ra symbol thật, ghi lại vào `.rem-graph/terms.json`.
7. Tin tưởng index cấu trúc; chỉ đọc lại trực tiếp các file được báo cũ.
8. Dùng `rem-graph sync <project>` cho cập nhật hằng ngày; chỉ chạy `index` khi cần dựng lại toàn
   bộ.

</details>

Chi tiết tích hợp: [`docs/cli.md`](../cli.md), [`docs/mcp.md`](../mcp.md) và
[`editors/zed/README.md`](../../editors/zed/README.md).

---

## Tính tất định và an toàn

RemGraph đảm bảo node ID ổn định theo byte, golden fixture chuẩn, tương đương schema SQLite, thứ tự
tất định, truy cập file khép kín trong dự án và fail closed khi mơ hồ; kết quả `sync` tăng dần được
đối chiếu liên tục với lần dựng lại sạch. Đồ thị tĩnh không tự quan sát được reflection, dynamic
dispatch hay event bus — dùng [flows](#flows-giữ-mọi-thay-đổi-đi-đúng-luồng-nghiệp-vụ-thật) để nối
tiếp các ranh giới đó. Xem [`docs/data-model.md`](../data-model.md),
[`docs/equivalence.md`](../equivalence.md) và [`SECURITY.md`](../../SECURITY.md).

<details>
<summary>Tra nhanh xử lý sự cố</summary>

| Triệu chứng                                                | Nguyên nhân thường gặp                                          | Cách xử lý                                                                                                                    |
| :--------------------------------------------------------- | :-------------------------------------------------------------- | :---------------------------------------------------------------------------------------------------------------------------- |
| `explore` bỏ lỡ cụm từ của nhóm                            | Cụm từ chưa khai báo, `terms.json` lỗi hoặc thiếu mô hình 32 MB | Thêm [term](#terms-nối-ngôn-ngữ-đội-ngũ-với-tên-trong-code); chạy `rem-graph terms check -p .` và `rem-graph status . --json` |
| Bước flow báo `missing`, `ambiguous` hoặc `moved`          | Symbol bị đổi tên hoặc trùng giữa nhiều file                    | Chạy `rem-graph flows check -p .`, cập nhật `symbol` hoặc chỉ rõ `file`                                                       |
| Câu trả lời mở đầu bằng "edited since the last index sync" | File đã sửa sau lần sync gần nhất                               | Đọc trực tiếp file liệt kê; chạy `rem-graph sync .` nếu chưa bật watcher                                                      |
| `sync` tầng gốc từ chối và liệt kê đường dẫn               | Có tầng con đang hoạt động và worktree `main` chưa sạch         | Commit hoặc stash trên `main`; lệnh đọc vẫn trả lời từ bản sạch gần nhất                                                      |
| Worktree nhắc chạy `init --parent`                         | Nhánh chưa đăng ký tầng                                         | Chạy `rem-graph init <worktree> --parent <parent>`                                                                            |
| Daemon khởi động lại sau đợt sync lớn                      | Vượt `memory_limit_mb` và tự nhả RAM an toàn                    | Tăng `memory_limit_mb` (hoặc đặt `0` để tắt); xem `daemon.log`                                                                |
| Còn file khóa cũ sau khi máy sập                           | Daemon trước thoát khi đang giữ khóa                            | Chạy `rem-graph unlock .`                                                                                                     |

Xem thêm: [`docs/troubleshooting.md`](../troubleshooting.md).

</details>

---

## Phát triển

```bash
git clone https://github.com/HungNguyenThac/rem-graph.git
cd rem-graph
make hooks
make check
```

`make check` (`make ci`) chạy toàn bộ quy trình kiểm định cục bộ; `make pre-ci` bổ sung bước đóng
gói và chạy thử bản phát hành. Đọc [`CONTRIBUTING.md`](../../CONTRIBUTING.md) và
[`AGENTS.md`](../../AGENTS.md) trước khi mở PR.

## Tài liệu

- [`docs/README.md`](../README.md) — bản đồ tài liệu đầy đủ
- [`docs/architecture.md`](../architecture.md) — thiết kế workspace và runtime
- [`docs/cli.md`](../cli.md) — tham chiếu lệnh CLI đầy đủ
- [`docs/mcp.md`](../mcp.md) — transport, tool và thiết lập client MCP
- [`docs/data-model.md`](../data-model.md) — schema SQLite và lưu trữ phân tầng
- [`docs/languages.md`](../languages.md) — phạm vi ngôn ngữ và ranh giới phân tích
- [`docs/equivalence.md`](../equivalence.md) — hợp đồng golden tất định
- [`docs/benchmark-comparison.md`](../benchmark-comparison.md) — phương pháp và dữ liệu so sánh ba công cụ
- [`docs/upstream-sync/UPSTREAM.md`](../upstream-sync/UPSTREAM.md) — sổ cái upstream
- [`docs/troubleshooting.md`](../troubleshooting.md) — quy trình chẩn đoán

## Lời cảm ơn

RemGraph được phát triển dựa trên kho mã nguồn gốc
[sunerpy/codegraph-rust](https://github.com/sunerpy/codegraph-rust) (xem
[`NOTICE`](../../NOTICE)). Xin chân thành cảm ơn tác giả [sunerpy](https://github.com/sunerpy)
đã xây dựng và duy trì phiên bản Rust gốc, đặt nền móng cho dự án này.

## Giấy phép

MIT — xem [`LICENSE-MIT`](../../LICENSE-MIT).
