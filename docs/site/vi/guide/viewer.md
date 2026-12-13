# Trình xem trình duyệt <StatusTag status="preview" />

Trang này hướng dẫn mở trình xem trình duyệt của RemGraph và giải thích công dụng của từng góc nhìn.

Trình xem đọc index có sẵn của dự án và hiển thị trên trình duyệt ngay trên máy bạn: một symbol kèm caller, mã nguồn và callee đặt cạnh nhau, dàn ý của file, đường gọi từ hàm này sang hàm khác, bản đồ module của repository, hệ phân cấp kiểu và phần code không có nơi nào chạm tới. Đây là tính năng **xem trước (preview)**: mặc định tắt trừ khi bạn bật lên, và các góc nhìn vẫn có thể thay đổi. Giao diện trình xem hiện chỉ có tiếng Anh.

## Mở trình xem

```sh
REM_GRAPH_UI=1 rem-graph ui               # dự án đã lập index hiện tại
REM_GRAPH_UI=1 rem-graph ui ~/code/my-app # một dự án đã lập index khác
REM_GRAPH_UI=1 rem-graph ui --no-open     # in URL, không tự mở trình duyệt
REM_GRAPH_UI=1 rem-graph ui --read-only   # từ chối mọi thao tác ghi (trail, flow, term) và tắt chỉnh sửa
```

Nếu không có `REM_GRAPH_UI=1`, lệnh sẽ bị từ chối và ẩn khỏi `--help`. Trình xem chỉ lắng nghe trên `127.0.0.1`, ở cổng 4747 hoặc cổng trống tiếp theo (`--port` để chọn cổng), và dừng bằng `Ctrl+C`.

Trình xem không bao giờ dựng hay sửa index: hãy lập index trước bằng `rem-graph init`. Nó chỉ ghi những gì bạn chủ động lưu trên trình duyệt: **trail** trong `.rem-graph/ui/trails/`, **business flow** của dự án tại `<flows dir>/<id>.json`, và **query term** của dự án trong `terms.json` (hoặc `[terms] file`). Khi chạy với `--read-only`, cả ba đường ghi này đều bị từ chối với HTTP 403 và chế độ chỉnh sửa trên trình duyệt bị tắt.

Nhấn `Ctrl+K` (`⌘K` trên macOS) ở bất kỳ đâu để tìm symbol hoặc file, hoặc hỏi đường đi như `how does checkout reach tax`.

## Trang bắt đầu (Start)

<ScreenFigure src="/screens/viewer-home-light.webp" dark="/screens/viewer-home-dark.webp" width="1440" height="900" alt="Trang bắt đầu của trình xem trên repository này: tên dự án và trạng thái index, ba lối vào, cùng các thẻ cấu trúc index, trail đã lưu, symbol được phụ thuộc nhiều nhất, điểm bắt đầu của code, test theo phạm vi phủ và file theo ngôn ngữ." />

Trình xem mở ra trang bắt đầu dựa trên dữ liệu đã có trong index. Dưới tên dự án và trạng thái index là ba lối vào: **Open the map**, **Search** và **Read a flow**. Các thẻ phía dưới cho thấy:

- thành phần đồ thị theo loại node và cạnh;
- các trail bạn đã lưu;
- những symbol production được nhiều code phụ thuộc nhất;
- nơi code bắt đầu chạy: các file có mã thực thi ở cấp cao nhất hoặc các route khi index ghi nhận route;
- các file test chạm tới nhiều file khác nhất;
- số file đã lập index theo từng ngôn ngữ.

Mọi tên hiển thị đều bấm mở thẳng tới symbol hoặc file đó, và **All entry points** liệt kê đầy đủ mọi điểm vào theo từng file.

## Góc nhìn Symbol

<ScreenFigure src="/screens/viewer-symbol-light.webp" dark="/screens/viewer-symbol-dark.webp" width="1440" height="900" alt="Góc nhìn Symbol của phương thức IndexPaths::resolve: caller ở cột trái, mã nguồn đánh dấu từng lời gọi ở giữa, và các hàm nó gọi ở cột phải." />

Cột giữa hiển thị mã nguồn của symbol, mỗi lời gọi được đánh dấu bên lề và liên kết sang cột phải liệt kê các hàm được gọi. Cột trái liệt kê các caller gom theo file. Phía dưới là **blast radius** thống kê phạm vi ảnh hưởng khi sửa: caller trực tiếp, caller trong phạm vi ba bước, cùng các file production và file test nằm trong đó. Thanh trail phía trên giữ lại lộ trình bạn đã đi qua.

## Phân cấp kiểu (Type hierarchy)

<ScreenFigure src="/screens/viewer-hierarchy-light.webp" dark="/screens/viewer-hierarchy-dark.webp" width="1440" height="900" alt="Góc nhìn Symbol của trait FrameworkResolver, kèm cây phân cấp kiểu liệt kê tám kiểu triển khai nó." />

Với class, interface hoặc trait, góc nhìn Symbol bổ sung cây phân cấp kiểu: phần nó kế thừa/triển khai ở trên, và phần kế thừa/triển khai nó ở dưới. Lời gọi đi qua một kiểu như vậy được đánh dấu nếu điều phối tới nhiều triển khai vì không có duy nhất một đích tĩnh.

## Góc nhìn File

<ScreenFigure src="/screens/viewer-file-light.webp" dark="/screens/viewer-file-dark.webp" width="1440" height="900" alt="Góc nhìn File của index_paths.rs: các file import nó ở bên trái, dàn ý với số liên kết vào/ra ở giữa, và các file nó import ở bên phải." />

Dàn ý của file liệt kê các symbol theo đúng thứ tự trong mã nguồn kèm số lượng tham chiếu vào và ra. Hai cột bên là các file import file này và các file nó import; các tên nằm ngoài index (như thư viện chuẩn) vẫn được liệt kê nhưng không gắn link. **Whole-file source** hiển thị toàn bộ mã nguồn từng dòng kèm các lời gọi.

## Góc nhìn Flow

<ScreenFigure src="/screens/viewer-flow-light.webp" dark="/screens/viewer-flow-dark.webp" width="1440" height="900" alt="Góc nhìn Flow từ cmd_explore tới explore_file_header: năm thẻ tương ứng từng bước gọi, mỗi thẻ mở đúng dòng phát sinh lời gọi tiếp theo, cùng bảng chi tiết từng bước và mức độ tin cậy." />

Flow trả lời câu hỏi "A đi tới B bằng cách nào": mỗi thẻ là một bước, mở ngay tại dòng gọi bước kế tiếp, và bảng phía dưới liệt kê vị trí lời gọi cùng độ tin cậy khi phân giải. Ảnh chụp trên là lệnh `rem-graph explore` đi tới engine cũng phục vụ tool MCP. Khi không có chuỗi lời gọi tĩnh nào nối hai đầu, trình xem sẽ thông báo và nêu các lý do thường gặp như callback hay reflection.

## Bản đồ kiến trúc (Map)

<ScreenFigure src="/screens/viewer-map-light.webp" dark="/screens/viewer-map-dark.webp" width="1440" height="900" alt="Bản đồ kiến trúc của thư mục crates: mỗi crate là một khối có số symbol và số file, xếp tầng sao cho mỗi crate nằm phía trên các crate nó phụ thuộc." />

Bản đồ gom file thành module và sắp tầng theo quan hệ phụ thuộc: mỗi module nằm cao hơn các module nó phụ thuộc, nên lớp nền tảng ở dưới và điểm vào ở trên. Độ dày nét nối thể hiện số lời gọi, import và tham chiếu kiểu giữa hai module. Chọn thư mục và độ sâu gom nhóm ở cột phải; dùng **Copy image** và **Download SVG** để xuất bản đồ.

## Code không có đường tới (Dead code)

<ScreenFigure src="/screens/viewer-dead-light.webp" dark="/screens/viewer-dead-dark.webp" width="1440" height="900" alt="Góc nhìn Dead code: danh sách các symbol không có đường dẫn nào trong index chạm tới, và cột phải giải thích số symbol không có tham chiếu vào đã được lọc bỏ khỏi danh sách cùng lý do." />

Dead code liệt kê các symbol không có tham chiếu nào trong index chạm tới, ưu tiên phần lớn trước. Cột phải giải thích những mục đã được loại trừ khỏi danh sách và lý do: symbol được export, file test, symbol trong file component mà markup có thể gọi tới, v.v. Phần còn lại nghĩa là không có tham chiếu tĩnh, chưa phải bằng chứng chắc chắn mã không dùng: macro, trait object hoặc reflection vẫn có thể gọi tới.

## Business flows, query terms và layers

- **Business flows** (`#/flows`): xem, tạo, sửa và xóa các business flow đã khai báo trong `.rem-graph/flows/` (hoặc thư mục `[flows] dir`); bị tắt chỉnh sửa khi chạy `--read-only`.
- **Query terms** (`#/terms`): xem và chỉnh sửa các thuật ngữ miền nghiệp vụ trong `terms.json` (hoặc `[terms] file`); bị tắt chỉnh sửa khi chạy `--read-only`.
- **Layers** (`#/layers`): kiểm tra các layer của chỉ mục dùng chung, quan hệ với layer cha và danh sách file thêm mới, chỉnh sửa, đã xóa của từng layer.

## Start, entry points, screens và steps

Trang bắt đầu tóm tắt index: thành phần đồ thị, symbol được phụ thuộc nhiều nhất, điểm bắt đầu thực thi và test phủ rộng nhất. **Entry points** liệt kê đầy đủ các điểm bắt đầu đó, ưu tiên các trail đã lưu lên đầu.

**Screens** và **Steps** cần các dữ kiện đồ thị mà phiên bản này chưa ghi nhận: Screens báo không tìm thấy điều hướng màn hình, còn Steps báo chưa thể vẽ bước. Xem những phần còn thiếu tại [Tham chiếu trình xem trình duyệt (English)](../../../ui.md#differences-from-upstream).

## Giao diện sáng/tối

Trình xem theo cài đặt sáng hoặc tối của hệ điều hành cho tới khi bạn chọn thủ công bằng nút giao diện ở dưới thanh trái. Khi chiều rộng dưới 600 px, thanh tab thay thế cột trái và góc nhìn Symbol hiển thị từng khung một.

## Cơ chế an toàn

Trình xem chỉ lắng nghe trên `127.0.0.1`. Nó từ chối các yêu cầu có `Host` hoặc `Origin` không phải của chính nó, và từ chối yêu cầu ghi không có header hợp lệ. Nó chỉ mở các file nằm trong danh sách index của dự án. Xem danh sách kiểm tra đầy đủ tại [Tham chiếu trình xem trình duyệt (English)](../../../ui.md#boundary).
