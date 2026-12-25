# Câu hỏi thường gặp

Trang này giải đáp các câu hỏi phổ biến nhất khi bắt đầu sử dụng RemGraph.

## RemGraph có dùng AI hay gửi mã nguồn của tôi ra ngoài không?

Không. Tệp thực thi `rem-graph` không chạy LLM hay suy luận đám mây; mọi bước lập index và truy vấn đều chạy hoàn toàn trên máy bạn. Mô hình duy nhất đi kèm là bảng embedding tĩnh (`potion-code-16M-v2`, hoặc gói thêm Blink nếu bạn yêu cầu) mà `explore` dùng để tìm code từ câu hỏi bằng ngôn ngữ tự nhiên. Chỉ các script cài đặt mới kết nối mạng để tải bản phát hành từ GitHub và mô hình đó từ Hugging Face. Xem chi tiết mọi tệp RemGraph đọc, ghi và cổng lắng nghe tại [Dữ liệu và mạng](../privacy.md).

## Có nên commit thư mục `.rem-graph/` vào Git không?

Không. Đây là bộ nhớ đệm cục bộ có thể dựng lại từ mã nguồn bất cứ lúc nào và phụ thuộc vào đường dẫn trên máy. Khi RemGraph tạo mới thư mục index, nó đặt sẵn một tệp `.gitignore` bên trong để không xuất hiện trong `git status` mà không cần sửa `.gitignore` gốc. Nếu thư mục đã tồn tại từ trước, RemGraph không tự sửa; hãy tự thêm vào `.gitignore` của dự án nếu vẫn thấy xuất hiện.

## Tôi thấy một lời gọi hàm trong code nhưng index không có. Vì sao?

Thường rơi vào một trong các trường hợp sau:

- lời gọi đi qua cơ chế chỉ xác định lúc chạy (runtime): callback, reflection, hoặc tên tạo từ chuỗi;
- tên khớp với nhiều định nghĩa và ngữ cảnh tĩnh không đủ để quyết định giữa chúng;
- file thuộc ngôn ngữ RemGraph không phân tích, bị loại bởi `.gitignore` hay `config.toml`, hoặc lớn hơn `indexing.max_file_size`;
- file vừa sửa và chưa được lập lại index: chạy `rem-graph status` để xem các thay đổi đang chờ.

Chạy `rem-graph node <name>` để xem index đang biết gì về symbol đó nhằm khoanh vùng nguyên nhân.

## Công cụ báo index thuộc về vị trí khác trên hệ thống tệp

Dự án đã được di chuyển hoặc sao chép kèm thư mục `.rem-graph/`. Mỗi index gắn với vị trí nơi nó được tạo, nên RemGraph từ chối dùng ở vị trí khác thay vì trả lời sai file. Chạy `rem-graph init <project>` tại vị trí mới để tạo lại.

## Công cụ báo index được tạo bởi phiên bản RemGraph mới hơn

Một bản phát hành mới hơn đã dựng index này, còn bản `rem-graph` đang đọc lại cũ hơn. RemGraph không đoán định dạng mà nó không biết. Hãy cập nhật mọi bản cài đặt (kể cả bản mà agent hoặc trình soạn thảo gọi tới) bằng script cài đặt, sau đó khởi động lại các agent và trình soạn thảo đang mở.

## Agent luôn hỏi `projectPath` ở mọi lời gọi

MCP server chưa xác định được dự án mặc định. Hãy lập index dự án bằng `rem-graph init`, khởi chạy agent từ bên trong thư mục dự án, hoặc ghim dự án trong cấu hình agent bằng `-p <project>`. Xem [Kết nối coding agent](../guide/agents.md#server-trả-lời-cho-dự-án-nào).

## Lệnh báo đang bị khóa (lock) hoặc có vẻ bị treo

Có thể một tiến trình RemGraph khác đang ghi vào cùng index; hãy chờ tiến trình đó hoàn tất. Nếu tiến trình trước bị dừng đột ngột và để lại khóa, chạy `rem-graph unlock <project>` để gỡ khóa chết mà không ảnh hưởng tiến trình đang chạy. Nếu bước lập index chậm, chạy `rem-graph index --debug-log index.jsonl` để ghi thời gian từng file; xem cách đọc log tại [Xử lý sự cố (English)](../../../troubleshooting.md).

## Công cụ có chạy trên Windows và WSL không?

Có. Windows có sẵn bản dựng riêng cho x86_64 và ARM64. Trong WSL, index mới cho dự án nằm trên ổ đĩa Windows (`/mnt/c/…`) sẽ được lưu vào thư mục riêng `.rem-graph-wsl/` vì cơ chế khóa của SQLite không hoạt động ổn định qua ranh giới Windows và WSL; index có sẵn trong `.rem-graph/` tại đó vẫn được giữ nguyên. Cơ chế theo dõi file tự động tắt dưới `/mnt/`.

## Vì sao `rem-graph status` chỉ in `OK`?

Mặc định `rem-graph status` in tóm tắt gọn một dòng để tiết kiệm token cho coding agent, đồng thời vẫn hiển thị các file đang chờ đồng bộ, lỗi hoặc cảnh báo WAL quá lớn. Truyền `-v` (`--verbose`) để xem đầy đủ thống kê, hoặc `--json` cho script.

## Các hook do `rem-graph install` cài có tác dụng gì và làm sao để bỏ qua?

Mặc định `rem-graph install` cài ba hook cấp dự án (cần Node.js): `search-method-guard` (chỉ lệnh tìm kiếm cấu trúc sang RemGraph: Claude Code và Codex vẫn chạy lệnh kèm lời nhắc, Cursor và Antigravity từ chối), `large-read-guard` (giới hạn các lần đọc file quá dài và đính kèm dàn ý Markdown) và `ponytail` (kỷ luật viết code gọn nhẹ, tự chống trùng lặp nếu đã cài toàn cục). Truyền `--no-hooks` để bỏ qua, hoặc gỡ bằng `rem-graph uninstall`.

## Báo lỗi bằng cách nào?

Mở một issue trên [GitHub](https://github.com/HungNguyenThac/rem-graph/issues) kèm phiên bản (`rem-graph --version`), hệ điều hành, lệnh đã chạy và output. Với lỗi lập index, đính kèm log chẩn đoán mô tả tại [Xử lý sự cố (English)](../../../troubleshooting.md). Log chỉ ghi đường dẫn tương đối trong dự án và thời gian xử lý, không chứa mã nguồn, nội dung file hay biến môi trường.
