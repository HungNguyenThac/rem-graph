# RemGraph là gì

Trang này giải thích những câu hỏi RemGraph trả lời được, cách công cụ xây dựng câu trả lời và giới hạn của nó.

<FlowDiagram kind="engine-overview" locale="vi" aria-label="Tổng quan kiến trúc RemGraph: một binary Rust phân tích mã nguồn bằng tree-sitter vào SQLite/FTS5 cục bộ, phục vụ CLI, MCP và Viewer UI." caption="Một binary Rust duy nhất phục vụ Terminal CLI, MCP agent và Viewer UI cục bộ từ chung một kho SQLite/FTS5." />

RemGraph đọc repository một lần bằng tree-sitter, lưu mọi symbol cùng mọi lời gọi, import và tham chiếu giữa các symbol vào một SQLite index cục bộ, rồi trả lời các câu hỏi về cấu trúc mã nguồn từ index đó:

- Hàm này được định nghĩa ở đâu và trông như thế nào?
- Ai gọi nó, và nó gọi những gì?
- Nếu tôi sửa nó, những symbol và file nào bị ảnh hưởng, kể cả các caller của caller?
- Một hàm đi tới một hàm khác bằng đường nào?
- Những test nào chạm tới đoạn code này?

Tìm kiếm văn bản chỉ tìm chuỗi ký tự. Nó không phân biệt được lời gọi hàm với comment nhắc cùng tên, một phương thức với phương thức cùng tên ở kiểu khác, hay caller trực tiếp với caller cách ba bước. RemGraph trả lời dựa trên cấu trúc đã phân tích thay vì khớp chuỗi.

## Cách hoạt động

1. **Phân tích (Parse).** Mỗi file được phân tích bằng grammar tương ứng với ngôn ngữ của nó. Hàm, class, phương thức, import, vị trí gọi và tham chiếu trở thành node và cạnh (edge).
2. **Phân giải (Resolve).** Các tham chiếu được ghép với định nghĩa trên nhiều file, ưu tiên qua import trước rồi mới theo tên. Mỗi cạnh ghi lại cách ghép và mức độ tin cậy; tham chiếu không khớp sẽ giữ nguyên trạng thái chưa phân giải.
3. **Lưu trữ (Store).** Node, cạnh và chỉ mục tìm kiếm toàn văn (full-text search) được lưu vào SQLite trong thư mục `.rem-graph/` của dự án. SQLite được tích hợp sẵn trong tệp thực thi.
4. **Truy vấn (Query).** Mọi lệnh và tool đều đọc từ index đó, không quét lại repository mỗi lần hỏi.
5. **Giữ index luôn mới.** Một tiến trình nền theo dõi dự án và lập lại index cho các file thay đổi. Xem chi tiết tại [Giữ index luôn mới](keeping-current.md).

## Một index, ba lối vào

| Lối vào               | Dành cho                        | Bắt đầu với                                                                 |
| --------------------- | ------------------------------- | --------------------------------------------------------------------------- |
| Dòng lệnh (CLI)       | bạn, script và CI               | `rem-graph explore`, `rem-graph search`, `rem-graph impact`                 |
| MCP server            | coding agent và trình soạn thảo | `rem-graph serve --mcp`, tự ghi vào cấu hình agent bằng `rem-graph install` |
| Trình xem trình duyệt | trực quan hóa cấu trúc mã nguồn | `REM_GRAPH_UI=1 rem-graph ui` (bản xem trước)                               |

Dòng lệnh và các tool MCP chạy cùng một engine. `rem-graph explore` in ra đúng nội dung mà tool `rem_graph_explore` trả về cho agent, nên bạn có thể kiểm chứng lại chính xác những gì agent nhận được.

## Cùng một câu trả lời mỗi lần

RemGraph không chứa mô hình ngôn ngữ lớn và không gọi dịch vụ AI bên ngoài. Để định vị code từ câu hỏi bằng ngôn ngữ tự nhiên, `semantic` và `explore` kết hợp xếp hạng BM25 cục bộ với một bảng embedding tĩnh tùy chọn (`potion-code-16M-v2`, khoảng 32 MB, chạy ngoại tuyến) nhằm tìm các symbol xuất phát; bản thân đồ thị mã nguồn không bao giờ phụ thuộc vào mô hình này. Quá trình phân tích và phân giải mang tính tất định, nên cùng tập file và cấu hình luôn tạo ra cùng một index và cùng câu hỏi cấu trúc luôn cho ra cùng kết quả trên mọi máy. Lệnh cập nhật tăng dần `rem-graph sync` hội tụ hoàn toàn với bản dựng lại từ đầu, và bộ test của dự án kiểm chứng điều này theo từng byte.

Bên trên đồ thị nền, RemGraph bổ sung các lớp cấu trúc do nhóm bạn làm chủ:

- **[Từ điển thuật ngữ](terms.md) (`rem-graph terms`):** ánh xạ tất định các cụm từ nghiệp vụ của dự án sang symbol mã nguồn.
- **[Luồng nghiệp vụ](flows.md) (`rem-graph flows`):** ghi nhận các hành trình nhiều bước gắn với symbol thật và kiểm chứng khi code thay đổi.
- **[Layer-Lens](layer-lens.md) (`rem-graph init --parent`):** tách biệt các worktree theo nhánh dưới dạng layer delta nhẹ dùng chung index gốc.
- **Đọc tài liệu Markdown (`rem-graph node <doc.md>`):** trả về dàn ý tiêu đề và từng mục cụ thể mà không cần nạp cả file dài vào ngữ cảnh.

## Những điều RemGraph không làm

- **Không suy luận LLM và không dùng cơ sở dữ liệu vector trên cloud.** Tìm kiếm ngữ nghĩa lai cục bộ chỉ giúp tìm đúng symbol xuất phát; RemGraph không tóm tắt code bằng LLM và không gửi embedding ra ngoài.
- **Không phán xét đúng sai.** Công cụ chỉ ra quan hệ và phạm vi ảnh hưởng; code có đúng hay không vẫn thuộc về trình biên dịch, linter và bộ test của bạn.
- **Không biết hành vi chỉ xuất hiện lúc chạy (runtime).** Reflection, callback đăng ký lúc chạy và lời gọi tạo từ chuỗi không để lại cạnh tĩnh, nên đường đi qua chúng không xuất hiện. Lời gọi qua interface hoặc trait có nhiều triển khai sẽ được báo đúng bản chất đó thay vì gán cứng vào một triển khai.
- **Tập ngôn ngữ cố định.** File thuộc ngôn ngữ mà RemGraph không phân tích sẽ không nằm trong đồ thị. [Ngôn ngữ hỗ trợ (English)](../../../languages.md) liệt kê những gì từng cấp ngôn ngữ trích xuất được.

## Bước tiếp theo

- [Cài đặt](install.md)
- [Bắt đầu nhanh](quick-start.md)
- [Kết nối coding agent](agents.md)
