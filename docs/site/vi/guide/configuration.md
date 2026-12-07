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

Khi tệp này tồn tại, nó phải có bảng `[app]` chứa trường `name`; nếu thiếu, mọi lệnh sẽ dừng với lỗi `missing field`. Mọi thiết lập khác đều là tùy chọn:

| Thiết lập                | Mặc định                                                                               | Tác dụng                                                                                                                                                                                  |
| ------------------------ | -------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `app.name`               | —                                                                                      | Tên dự án.                                                                                                                                                                                |
| `app.log_level`          | `info`                                                                                 | Mức độ log RemGraph ghi ra standard error.                                                                                                                                                |
| `indexing.exclude`       | không                                                                                  | Đường dẫn loại khỏi index, viết theo quy tắc `.gitignore` (`static/`, `gen*`).                                                                                                            |
| `indexing.include`       | không                                                                                  | Đường dẫn vẫn lập index dù `.gitignore` bỏ qua (cho mã nguồn được quản lý bởi hệ thống VCS thứ hai). `exclude` vẫn ưu tiên hơn, và thư mục phụ thuộc như `node_modules` không bị đưa lại. |
| `indexing.ignore_dirs`   | các thư mục phụ thuộc, bản dựng và cache như `node_modules`, `target`, `dist`, `.venv` | Tên thư mục bị bỏ qua ở mọi độ sâu. Danh sách khai báo ở đây sẽ **thay thế** danh sách mặc định, nên hãy lặp lại các mục mặc định bạn muốn giữ.                                           |
| `indexing.ignore_paths`  | thư mục tài nguyên Android `res/`                                                      | Mẫu đường dẫn bỏ qua mặc định, theo cú pháp `.gitignore`.                                                                                                                                 |
| `indexing.max_file_size` | `1048576` (1 MiB)                                                                      | Các file lớn hơn được ghi nhận nhưng không phân tích cú pháp.                                                                                                                             |
| `indexing.deprioritize`  | không                                                                                  | Đường dẫn vẫn lập index nhưng xếp hạng thấp hơn code của bạn trong `search` và `explore`.                                                                                                 |
| `watch.enabled`          | `true`                                                                                 | Tiến trình nền có theo dõi thay đổi file hay không.                                                                                                                                       |
| `watch.debounce_ms`      | `2000`                                                                                 | Thời gian watcher chờ một loạt thay đổi lắng xuống trước khi cập nhật.                                                                                                                    |

Các tệp `.gitignore` của dự án (từ gốc tới từng thư mục con) cũng có hiệu lực: những gì chúng bỏ qua thì RemGraph không lập index. Thay đổi trong `config.toml` hoặc `.gitignore` có hiệu lực mà không cần khởi động lại; chạy `rem-graph sync` nếu không có tiến trình nền đang chạy.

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

Khóa được so khớp không cần dấu chấm đầu và không phân biệt hoa thường. Tên ngôn ngữ không được nhận diện sẽ bị bỏ qua, còn tệp sai định dạng sẽ được bỏ qua kèm thông báo lỗi trong log thay vì dừng lập index. Xem [Tham chiếu CLI (English)](../../../cli.md#custom-extension-mapping-rem-graphrem-graphjson).

## Biến môi trường

| Biến                               | Mục đích                                                                          |
| ---------------------------------- | --------------------------------------------------------------------------------- |
| `REM_GRAPH_NO_DAEMON=1`            | Chạy trực tiếp trên foreground và không khởi chạy tiến trình nền (cho CI/script). |
| `REM_GRAPH_NO_WATCH=1`             | Giữ tiến trình nền nhưng tắt theo dõi thay đổi file.                              |
| `REM_GRAPH_WATCH_DEBOUNCE_MS`      | Thời gian chờ gộp thay đổi của watcher, tính bằng mili giây.                      |
| `REM_GRAPH_DAEMON_IDLE_TIMEOUT_MS` | Thời gian tiến trình nền ở lại sau khi client cuối cùng ngắt kết nối.             |
| `REM_GRAPH_MCP_TOOLS`              | Danh sách tool MCP hiển thị cho agent.                                            |
| `REM_GRAPH_DIR`                    | Dùng tên thư mục khác thay cho `.rem-graph` bên trong dự án.                      |
| `REM_GRAPH_UI=1`                   | Bật trình xem trình duyệt (bản xem trước).                                        |

Xem danh sách đầy đủ kèm khoảng giá trị và mặc định tại [Tham chiếu CLI (English)](../../../cli.md#environment-variable-reference).
