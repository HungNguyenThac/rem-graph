# Đóng góp phát triển

Trang này dành cho những ai muốn biên dịch RemGraph từ mã nguồn, chỉnh sửa mã hoặc cải thiện trang tài liệu này.

RemGraph là phần mềm mã nguồn mở theo giấy phép MIT. Mã nguồn, nơi theo dõi lỗi và pull request nằm trên [GitHub](https://github.com/HungNguyenThac/rem-graph). Dự án được viết lại bằng Rust từ dự án TypeScript [colbymchenry/codegraph](https://github.com/colbymchenry/codegraph), phát triển độc lập và theo dõi đồng bộ; xem lịch sử đối chiếu tại [sổ cái upstream](https://github.com/HungNguyenThac/rem-graph/blob/main/docs/upstream-sync/UPSTREAM.md).

## Biên dịch và kiểm thử

```sh
git clone https://github.com/HungNguyenThac/rem-graph
cd rem-graph
cargo build --release      # target/release/rem-graph
make check                 # định dạng, lint, test, guardrail: đúng cổng kiểm như CI
make pre-ci                # make check, thêm frontend trình xem và smoke test gói phát hành
```

Phiên bản Rust được khóa trong `rust-toolchain.toml`; cần có trình biên dịch C cho SQLite và các grammar. Phần frontend của trình xem trong `ui/` chỉ cần Node và npm khi bạn biên dịch lại nó; bản dựng sẵn đã được commit nên `cargo build` không bao giờ gọi Node.

## Cấu trúc mã nguồn

Workspace gồm các crate phụ thuộc một chiều từ các kiểu dữ liệu dùng chung lên tới dòng lệnh:

| Crate               | Đảm nhiệm                                                        |
| ------------------- | ---------------------------------------------------------------- |
| `rem-graph-core`    | kiểu dữ liệu dùng chung, cấu hình, ID node, logging              |
| `rem-graph-extract` | nhận diện ngôn ngữ và trích xuất bằng tree-sitter                |
| `rem-graph-store`   | lược đồ SQLite, migration, full-text search và truy vấn          |
| `rem-graph-resolve` | phân giải import, tên và các bộ phân giải framework              |
| `rem-graph-graph`   | duyệt đồ thị, tính impact, xếp hạng tìm kiếm                     |
| `rem-graph-embed`   | bộ nạp embedding tĩnh và xếp hạng tìm kiếm ngữ nghĩa lai         |
| `rem-graph-mcp`     | MCP server và các tool                                           |
| `rem-graph-watch`   | đồng bộ tăng dần (`sync`) và theo dõi file                       |
| `rem-graph-daemon`  | tiến trình nền, cơ chế khóa và đăng ký phiên                     |
| `rem-graph-ui`      | server trình xem trình duyệt và frontend nhúng sẵn               |
| `rem-graph-cli`     | lệnh `rem-graph` và bộ cài cấu hình agent                        |
| `rem-graph-bench`   | bộ kiểm chuẩn tương đương và benchmark; không đóng gói phát hành |

Xem thêm [Kiến trúc (English)](../../architecture.md) và [Mô hình dữ liệu (English)](../../data-model.md) để nắm luồng từ file tới câu trả lời và các bảng dữ liệu ở giữa.

## Các nguyên tắc mọi thay đổi phải giữ

- **Đầu ra tất định (deterministic).** Cùng mã nguồn và cấu hình cho ra cùng một index; `sync` hội tụ với dựng lại từ đầu.
- **Golden ổn định từng byte.** Đầu ra trích xuất được đối chiếu từng byte với chuẩn tham chiếu; xem cách tái tạo chuẩn khi chủ đích thay đổi tại [Tương đương hành vi (English)](../../equivalence.md).
- **Không đưa runtime mô hình AI vào build.** Không cho phép bất kỳ thư viện AI, LLM, inference, tokenizer hay cơ sở dữ liệu vector nào lọt vào build; có script guardrail kiểm soát. Đường dẫn embedding duy nhất là bộ mã hóa tĩnh viết tay đọc mô hình do script cài đặt tải; không có mô hình này (khi đã có semantic chunk), `explore` và `semantic` vẫn chạy BM25 kết hợp xếp hạng của Semble trên các chunk đã lập chỉ mục, và chỉ khi đặt `REM_GRAPH_SEMANTIC=0` (hoặc truy vấn index chưa có chunk) mới lùi về đầu ra thuần đồ thị.
- **Fail closed.** Câu trả lời mơ hồ hoặc không an toàn được giữ ở trạng thái chưa phân giải hoặc từ chối thẳng.

Quy ước đầy đủ (gồm thông điệp commit và quy trình phát hành) nằm tại [AGENTS.md](https://github.com/HungNguyenThac/rem-graph/blob/main/AGENTS.md) và [CONTRIBUTING.md](https://github.com/HungNguyenThac/rem-graph/blob/main/CONTRIBUTING.md).

## Chỉnh sửa trang tài liệu này

Các trang hướng dẫn và ảnh chụp màn hình nằm trong `docs/site/`, tài liệu tham chiếu chính thức nằm trong `docs/`, còn cấu hình và theme VitePress nằm trong `src/.vitepress/` ngay cạnh mã nguồn chúng mô tả — nhờ vậy một pull request thay đổi giao diện có thể đồng thời cập nhật và kiểm tra trang web. Xem hướng dẫn chạy preview cục bộ, kiểm tra dist và chụp màn hình tại `docs/site/README.md`.
