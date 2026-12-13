# Giữ index luôn mới

Trang này giải thích cách index tự cập nhật theo các chỉnh sửa của bạn, cách tự cập nhật thủ công và cách dùng RemGraph trong CI.

<FlowDiagram kind="engine-daemon" locale="vi" aria-label="Kiến trúc daemon chạy nền dùng chung của RemGraph phục vụ đồng thời nhiều coding agent và terminal từ một SQLite/FTS5 index." caption="Một tiến trình watcher nền dùng chung phục vụ Claude Code, Cursor, Codex và CLI với debounce 2 giây và tự tắt khi nhàn rỗi." />

## Chạy nền tự động

Khi một coding agent hoặc trình soạn thảo khởi chạy `rem-graph serve --mcp` cho một dự án đã lập index, RemGraph sẽ khởi chạy một tiến trình nền cho dự án đó hoặc kết nối vào tiến trình đang chạy. Tiến trình này theo dõi file trong dự án và lập lại index cho các file thay đổi sau một khoảng chờ ngắn nhằm gom nhiều lần lưu liên tiếp thành một đợt cập nhật (mặc định hai giây). Mọi agent, trình soạn thảo và terminal cùng làm việc trên dự án đó dùng chung một tiến trình, và tiến trình sẽ tự thoát vài phút sau khi client cuối cùng ngắt kết nối.

Watcher tự bỏ qua các thư mục mà index bỏ qua (`.gitignore`, `node_modules`, `target` và các mục mặc định khác), nên các cây thư mục phụ thuộc lớn không tốn tài nguyên. Chỉnh sửa `.rem-graph/config.toml`, `.rem-graph/rem-graph.json` hoặc `.gitignore` ở gốc dự án có hiệu lực ngay mà không cần khởi động lại.

Index cập nhật trễ sau lần lưu khoảng hai giây. Trong khoảng ngắn đó, một tool có thể đọc phải file có số dòng đã thay đổi so với lúc lưu index. RemGraph luôn kiểm tra lại file trước khi trích mã nguồn, và với file đã đổi sẽ hiển thị nguyên file hoặc không cắt theo số dòng cũ, đồng thời báo rõ file nào bị ảnh hưởng.

Cơ chế theo dõi file tự động tắt ở những nơi hệ thống tệp không hỗ trợ tốt: trên WSL với dự án nằm dưới `/mnt/`, và khi gốc dự án là thư mục home hoặc thư mục gốc của hệ thống tệp.

## Cập nhật thủ công

```sh
rem-graph sync .            # lập lại index phần thay đổi, bỏ phần đã xóa
rem-graph status .          # tóm tắt gọn OK hoặc phần đang chờ cập nhật (tiết kiệm token)
rem-graph status . -v       # xem đầy đủ thống kê, phân bổ và danh sách file đang chờ
rem-graph index --force .   # dựng lại từ đầu, chỉ dùng khi lệnh yêu cầu
```

`sync` so sánh kích thước và thời gian sửa đổi của từng file với index, chỉ đọc lại phần thay đổi và cập nhật mọi tham chiếu chịu ảnh hưởng. Kết quả giống hệt một lần dựng lại từ đầu; bộ test của dự án kiểm chứng điều này theo từng byte. Trong repository Git, `status` tận dụng Git khi đủ tin cậy để tìm file thay đổi nhanh trên dự án lớn.

## Trong CI và script

```sh
export REM_GRAPH_NO_DAEMON=1        # chạy trực tiếp ở foreground; không bật tiến trình nền
rem-graph init .                    # hoặc `rem-graph sync .` trên index đã cache
rem-graph affected src/pricing.ts -p . --filter 'tests/*'
```

`affected` nhận các file thay đổi và liệt kê các file phụ thuộc vào chúng theo tính bắc cầu cùng các file test nằm trong phạm vi đó, giúp pipeline chỉ chạy các test chịu tác động. `--depth` giới hạn độ sâu lần theo phụ thuộc.

Với `REM_GRAPH_NO_DAEMON=1`, `serve --mcp` cũng chạy ở foreground. Tại một thời điểm chỉ một server như vậy được phép giữ index cập nhật; server thứ hai sẽ thoát và chỉ rõ tiến trình đầu tiên. `serve --no-watch` vẫn đồng bộ một lần khi khởi động nhưng không tiếp tục theo dõi sau đó.

## Khi gặp lỗi hoặc kẹt khóa

- `rem-graph status .` giải thích lý do index không dùng được và in ra lệnh khắc phục.
- `rem-graph unlock .` gỡ khóa do tiến trình bị dừng đột ngột để lại, và không chạm vào khóa của tiến trình đang chạy.
- Xem đầy đủ biến môi trường điều chỉnh tiến trình nền tại [Tham chiếu CLI (English)](../../../cli.md#daemon-watch--environment-variables) và cách ghi log chẩn đoán tại [Xử lý sự cố (English)](../../../troubleshooting.md).
