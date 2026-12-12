---
description: "Mục lục hướng dẫn và tài liệu tham chiếu RemGraph: cài đặt cục bộ, bắt đầu nhanh, kết nối agent qua MCP, hook, cấu hình, trình xem trình duyệt và tham chiếu CLI/MCP."
---

# Tài liệu RemGraph

Sau khi [cài đặt và kiểm tra phiên bản](../../../docs/site/vi/guide/install.md), khởi tạo index hoặc kết nối coding agent ngay từ thư mục gốc của dự án:

```sh
rem-graph init .
rem-graph status . -v
rem-graph install --target=auto --yes --init
```

Index nằm trong thư mục `.rem-graph/` của dự án. Dùng thanh tìm kiếm (`⌘K` / `Ctrl+K`) trên thanh điều hướng để tìm nhanh mọi hướng dẫn, lệnh CLI và tool MCP.

## Hướng dẫn

<div class="rg-docs-grid">
<div class="rg-docs-card">

[RemGraph là gì](../../../docs/site/vi/guide/what-is-rem-graph.md)

Tổng quan kiến trúc, phân tích tất định, tìm kiếm ngữ nghĩa lai cục bộ, Terms, Flows và Layer-Lens.

</div>
<div class="rg-docs-card">

[Cài đặt](../../../docs/site/vi/guide/install.md)

Bản dựng sẵn cho macOS, Linux và Windows có xác minh SHA-256 và build attestation.

</div>
<div class="rg-docs-card">

[Bắt đầu nhanh](../../../docs/site/vi/guide/quick-start.md)

Lập index dự án mẫu và chạy thử `status`, `node`, `explore`, `search`, `callers`, `impact`.

</div>
<div class="rg-docs-card">

[Kết nối coding agent](../../../docs/site/vi/guide/agents.md)

Thiết lập MCP cấp dự án một lệnh, bộ hook mặc định, skill nhúng sẵn và kích hoạt theo từng IDE.

</div>
<div class="rg-docs-card">

[Guard Hooks cho Agent](../../../docs/site/vi/guide/hooks.md)

Bộ hook cấp dự án `search-method-guard`, `large-read-guard` (kèm outline Markdown) và `ponytail` trên 4 client.

</div>
<div class="rg-docs-card">

[Từ điển thuật ngữ (Terms)](../../../docs/site/vi/guide/terms.md)

Ánh xạ cụm từ nghiệp vụ và tiếng Việt trong `terms.json` sang symbol chính xác cho `explore` và `semantic`.

</div>
<div class="rg-docs-card">

[Luồng nghiệp vụ (Flows)](../../../docs/site/vi/guide/flows.md)

Khai báo hành vi nhiều bước trong `.rem-graph/flows/` (event, job, UI, test) để tự hiển thị trong mọi truy vấn.

</div>
<div class="rg-docs-card">

[Layer-Lens (Đa worktree)](../../../docs/site/vi/guide/layer-lens.md)

Layer con cô lập theo nhánh trên một root index `main` dùng chung với `init --parent`, `sync --reanchor` và `layers prune`.

</div>
<div class="rg-docs-card">

[Cấu hình](../../../docs/site/vi/guide/configuration.md)

Tinh chỉnh `.rem-graph/config.toml` (`[indexing]`, `[explore]`, `[node]`, `[terms]`, `[flows]`, `[daemon]`, `[layers]`).

</div>
<div class="rg-docs-card">

[Trình xem trình duyệt](../../../docs/site/vi/guide/viewer.md)

Khám phá caller, hệ phân cấp kiểu, luồng gọi, bản đồ module và dead code trực quan trên máy.

</div>
<div class="rg-docs-card">

[Giữ index luôn mới](../../../docs/site/vi/guide/keeping-current.md)

Daemon chạy nền dùng chung, theo dõi file, `sync` thủ công, `affected` trong CI và gỡ khóa.

</div>
</div>

## Tham chiếu (English)

<div class="rg-docs-grid">
<div class="rg-docs-card">

[Tham chiếu CLI (English)](../../../docs/cli.md)

Danh mục đầy đủ lệnh con, cờ, hook và biến môi trường của `rem-graph`.

</div>
<div class="rg-docs-card">

[Tham chiếu MCP (English)](../../../docs/mcp.md)

Toàn bộ 12 tool MCP, chế độ `skeleton`/`maxChars`, đọc tài liệu Markdown, giao thức stdio và HTTP.

</div>
<div class="rg-docs-card">

[Tham chiếu trình xem trình duyệt (English)](../../../docs/ui.md)

HTTP API cục bộ, cập nhật trực tiếp, ranh giới bảo mật và hướng dẫn phát triển frontend.

</div>
<div class="rg-docs-card">

[Ngôn ngữ hỗ trợ (English)](../../../docs/languages.md)

38 mã ngôn ngữ code & template theo 3 cấp trích xuất cùng ánh xạ đuôi file tùy chỉnh.

</div>
<div class="rg-docs-card">

[Hỗ trợ Godot (English)](../../../docs/godot.md)

Phân tích tĩnh GDScript, `.tscn`, `.tres`, `.gdshader` và kiểm tra tài nguyên bằng `rem-graph audit`.

</div>
<div class="rg-docs-card">

[Xử lý sự cố (English)](../../../docs/troubleshooting.md)

Khắc phục lập index chậm (`--debug`), lỗi hook/Node, `--global`, khóa/WAL và WSL `/mnt/`.

</div>
</div>

## Kiến trúc & benchmark (English)

<div class="rg-docs-grid">
<div class="rg-docs-card">

[Kiến trúc (English)](../../../docs/architecture.md)

Đồ thị phụ thuộc crate, luồng dữ liệu lập index, vòng đời daemon và ranh giới tất định.

</div>
<div class="rg-docs-card">

[Mô hình dữ liệu (English)](../../../docs/data-model.md)

Lược đồ SQLite, chỉ mục FTS5, lưu trữ phân tầng worktree, migration và chính sách kết nối.

</div>
<div class="rg-docs-card">

[Tương đương hành vi (English)](../../../docs/equivalence.md)

Công thức Node ID, các cấp oracle, chuẩn golden ổn định từng byte và quy tắc tái tạo.

</div>
<div class="rg-docs-card">

[Danh mục grammar (English)](../../../docs/grammar-manifest.md)

Các grammar tree-sitter, bộ trích xuất tùy chỉnh và hỗ trợ dàn ý tài liệu `tree-sitter-md`.

</div>
<div class="rg-docs-card">

[Trích xuất mã nhúng (English)](../../../docs/embedded-extraction.md)

Cách các bộ trích xuất Vue, Svelte, Astro, Razor, Liquid và MyBatis ánh xạ số dòng gốc.

</div>
<div class="rg-docs-card">

[Phương pháp benchmark (English)](../../../docs/benchmark.md)

Tập corpus cố định, lệnh chạy harness, giao thức A/B và yêu cầu bằng chứng tái lập.

</div>
<div class="rg-docs-card">

[Kết quả benchmark (English)](../../../docs/benchmark-results.md)

Trạng thái snapshot hiện tại và danh mục kiểm tra khi công bố kết quả đo chính thức.

</div>
<div class="rg-docs-card">

[So sánh benchmark (English)](../../../docs/benchmark-comparison.md)

Phương pháp và số liệu đo độ trễ, độ phủ, hiệu quả Terms và Layer-Lens kèm giới hạn đo.

</div>
</div>

## Khác

<div class="rg-docs-grid">
<div class="rg-docs-card">

[Câu hỏi thường gặp](../../../docs/site/vi/reference/faq.md)

Giải đáp nhanh về quyền riêng tư, `.rem-graph/`, `status` gọn, hook, khóa index và WSL.

</div>
<div class="rg-docs-card">

[Cộng đồng](../../../docs/site/vi/reference/community.md)

Các kênh chính thức: GitHub Issues, bản phát hành, trang Hỗ trợ và hướng dẫn đóng góp.

</div>
<div class="rg-docs-card">

[Quyền riêng tư](../../../docs/site/vi/privacy.md)

Danh sách đầy đủ mọi tệp RemGraph đọc/ghi, cam kết ngoại tuyến và các cổng lắng nghe.

</div>
<div class="rg-docs-card">

[Nhà phát triển](../../../docs/site/vi/developers.md)

Biên dịch từ mã nguồn, danh sách crate, nguyên tắc cốt lõi và quy trình cập nhật site.

</div>
</div>
