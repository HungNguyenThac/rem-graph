# Cấu hình

Trang này liệt kê các tùy chọn điều chỉnh những gì RemGraph lập index và cách xếp hạng kết quả.

RemGraph hoạt động ngay mà không cần cấu hình. Các thiết lập nằm trong hai tệp tùy chọn bên trong thư mục `.rem-graph/` của dự án, cùng một vài biến môi trường điều chỉnh tiến trình nền.

## `.rem-graph/config.toml`

```toml
[app]
name = "my-project"

[indexing]
exclude = ["static/", "docs/generated/"]
deprioritize = ["vendor/**"]
```

Mọi bảng và thiết lập đều là tùy chọn — `[app]` cùng tất cả các trường tự nhận giá trị mặc định nếu bỏ qua:

| Thiết lập                   | Mặc định                                                                               | Tác dụng                                                                                                                                                                                                                        |
| --------------------------- | -------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `app.name`                  | `"rem-graph"`                                                                          | Tên dự án.                                                                                                                                                                                                                      |
| `app.log_level`             | `"info"`                                                                               | Mức độ log được đọc một lần khi khởi động tiến trình từ `APP_CONFIG` (mặc định `"info"`). Đặt `app.log_level` trong `.rem-graph/config.toml` của dự án không có tác dụng khi chạy.                                              |
| `indexing.exclude`          | không                                                                                  | Đường dẫn loại khỏi index, viết theo quy tắc `.gitignore` (`static/`, `gen*`).                                                                                                                                                  |
| `indexing.include`          | không                                                                                  | Đường dẫn vẫn lập index dù `.gitignore` bỏ qua (cho mã nguồn được quản lý bởi hệ thống VCS thứ hai). `exclude` vẫn ưu tiên hơn, và thư mục phụ thuộc như `node_modules` không bị đưa lại.                                       |
| `indexing.ignore_dirs`      | các thư mục phụ thuộc, bản dựng và cache như `node_modules`, `target`, `dist`, `.venv` | Tên thư mục bị bỏ qua ở mọi độ sâu. Danh sách khai báo ở đây sẽ **thay thế** danh sách mặc định, nên hãy lặp lại các mục mặc định bạn muốn giữ.                                                                                 |
| `indexing.ignore_paths`     | thư mục tài nguyên Android `res/`                                                      | Mẫu đường dẫn bỏ qua mặc định, theo cú pháp `.gitignore`.                                                                                                                                                                       |
| `indexing.max_file_size`    | `1048576` (1 MiB)                                                                      | Các file lớn hơn được ghi nhận nhưng không phân tích cú pháp.                                                                                                                                                                   |
| `indexing.deprioritize`     | không                                                                                  | Đường dẫn vẫn lập index nhưng xếp hạng thấp hơn code của bạn trong `search` và `explore`.                                                                                                                                       |
| `watch.enabled`             | `true`                                                                                 | Tiến trình nền có theo dõi thay đổi file hay không.                                                                                                                                                                             |
| `watch.debounce_ms`         | `2000`                                                                                 | Thời gian watcher chờ một loạt thay đổi lắng xuống trước khi cập nhật.                                                                                                                                                          |
| `explore.default_mode`      | `"skeleton"`                                                                           | Chế độ đầu ra mặc định cho `explore` khi không truyền `mode`: `"skeleton"` (chữ ký, khoảng dòng và gợi ý đọc hàng loạt) hoặc `"full"` (kèm khối mã nguồn).                                                                      |
| `explore.max_chars`         | `6000` (chế độ skeleton)                                                               | Trần ký tự mặc định cho `explore` ở chế độ `"skeleton"` khi không truyền `maxChars` (giới hạn trong `2000`..ngân sách full-mode của dự án; không giới hạn chế độ `"full"` tường minh).                                          |
| `node.large_file_lines`     | `200`                                                                                  | Ngưỡng số dòng mà khi đọc file bằng `node` không kèm `offset`/`limit`, RemGraph trả về bản đồ symbol trước. Đặt `0` để tắt (vẫn áp dụng trần 2.000 dòng).                                                                       |
| `node.max_slice_lines`      | `200`                                                                                  | Số dòng tối đa cho mỗi lát cắt tường minh (`limit` hoặc khoảng dòng) trong `node`. Đặt `0` để tắt.                                                                                                                              |
| `node.max_output_chars`     | `9600`                                                                                 | Trần byte đầu ra inline cho `node` (`2000`–`50000`; khi không đặt, batch từ 2 symbol có trần `24000`; batch từ 3 symbol chỉ thu gọn hàm >120 dòng khi không vừa trần). Đặt `0` để khôi phục trần 50.000 byte và tắt tự thu gọn. |
| `terms.file`                | `.rem-graph/terms.json`                                                                | Đường dẫn tương đối tới bảng thuật ngữ dự án mà `search`, `explore` và `semantic` sử dụng.                                                                                                                                      |
| `terms.ignore_diacritics`   | `false`                                                                                | So khớp cụm thuật ngữ không phân biệt dấu (hữu ích cho tiếng Việt hoặc ngôn ngữ có dấu).                                                                                                                                        |
| `terms.explore_note`        | `false`                                                                                | Hiển thị ghi chú trong kết quả `explore` về các thuật ngữ đã được áp dụng.                                                                                                                                                      |
| `flows.dir`                 | `.rem-graph/flows`                                                                     | Thư mục tương đối chứa các tệp JSON (`<id>.json`) khai báo luồng nghiệp vụ (`flows`).                                                                                                                                           |
| `daemon.share_queries`      | `true`                                                                                 | Định tuyến lời gọi tool MCP qua daemon dùng chung của dự án để chỉ một tiến trình giữ index trong bộ nhớ.                                                                                                                       |
| `daemon.memory_limit_mb`    | `1536`                                                                                 | Tự khởi động lại daemon để giải phóng RAM khi mức chiếm dụng vượt ngưỡng này theo MiB (`0` để tắt).                                                                                                                             |
| `daemon.log_retention_days` | `7`                                                                                    | Xóa các dòng trong `daemon.log` cũ hơn số ngày này (`0` để giữ toàn bộ).                                                                                                                                                        |
| `layers.reanchor`           | `"manual"`                                                                             | Thời điểm layer con của worktree neo lại vào parent: `"manual"` (chỉ khi chạy `rem-graph sync --reanchor`) hoặc `"auto"` khi parent tiến tới commit đã có trong nhánh.                                                          |

Giá trị không hợp lệ trong các mục `[terms]`, `[flows]`, `[daemon]`, `[layers]`, `[node]` hoặc `[explore]` sẽ ghi cảnh báo và dùng lại mặc định của mục đó thay vì làm lỗi toàn bộ tệp cấu hình.

Các tệp `.gitignore` của dự án (từ gốc tới từng thư mục con) cũng có hiệu lực: những gì chúng bỏ qua thì RemGraph không lập index. Thay đổi trong `.rem-graph/config.toml` (trừ `app.log_level`) hoặc `.gitignore` có hiệu lực ở lần gọi CLI/MCP tiếp theo mà không cần khởi động lại; chạy `rem-graph sync` nếu không có tiến trình nền đang chạy.

## `.rem-graph/rem-graph.json`

Ánh xạ các đuôi file RemGraph chưa biết sang một ngôn ngữ được hỗ trợ:

```json
{
  "extensions": {
    ".blade": "php",
    ".x": "lua"
  }
}
```

Khóa được so khớp không cần dấu chấm đầu và không phân biệt hoa thường. Tên ngôn ngữ không được nhận diện sẽ bị bỏ qua, còn tệp sai định dạng sẽ được bỏ qua kèm thông báo lỗi trong log thay vì dừng lập index.

Bên cạnh `extensions`, `.rem-graph/rem-graph.json` còn hỗ trợ các trường tùy chọn `deprioritize` (mảng mẫu đường dẫn kiểu `.gitignore`; `[indexing] deprioritize` trong `config.toml` được áp dụng sau và ghi đè) và `godot.dsl` (`resourceFields`, `idFields`). Xem [Tham chiếu CLI (English)](../../../cli.md#custom-extension-mapping-rem-graphrem-graphjson).

## Biến môi trường

| Biến                               | Mục đích                                                                          |
| ---------------------------------- | --------------------------------------------------------------------------------- |
| `REM_GRAPH_NO_DAEMON=1`            | Chạy trực tiếp trên foreground và không khởi chạy tiến trình nền (cho CI/script). |
| `REM_GRAPH_NO_WATCH=1`             | Giữ tiến trình nền nhưng tắt theo dõi thay đổi file.                              |
| `REM_GRAPH_WATCH_DEBOUNCE_MS`      | Thời gian chờ gộp thay đổi của watcher, tính bằng mili giây.                      |
| `REM_GRAPH_DAEMON_IDLE_TIMEOUT_MS` | Thời gian tiến trình nền ở lại sau khi client cuối cùng ngắt kết nối.             |
| `REM_GRAPH_MCP_TOOLS`              | Danh sách tool MCP hiển thị cho agent.                                            |
| `REM_GRAPH_EXPLORE_MODE`           | Ghi đè chế độ mặc định của `explore` (`skeleton` hoặc `full`).                    |
| `REM_GRAPH_NODE_MAX_CHARS`         | Ghi đè trần byte inline cho `node` (`0` để lấy 50.000, hoặc `2000`–`50000`).      |
| `REM_GRAPH_DIR`                    | Dùng tên thư mục khác thay cho `.rem-graph` bên trong dự án.                      |
| `REM_GRAPH_UI=1`                   | Bật trình xem trình duyệt (bản xem trước).                                        |

Xem danh sách đầy đủ kèm khoảng giá trị và mặc định tại [Tham chiếu CLI (English)](../../../cli.md#environment-variable-reference).
