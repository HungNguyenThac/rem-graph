# Từ điển thuật ngữ (Terms Gate)

Ánh xạ ngôn ngữ nghiệp vụ mà đội ngũ dùng trong ticket, tin nhắn và tài liệu sản phẩm sang đúng tên symbol trong mã nguồn — không cần sửa một dòng code ứng dụng nào.

<FlowDiagram kind="terms-hybrid" locale="vi" aria-label="Cơ chế Terms Gate của RemGraph ánh xạ cụm từ nghiệp vụ trong câu hỏi sang các symbol đã khai báo cho explore, trong khi semantic dành kết quả cuối cho định nghĩa đã khai báo." caption="Terms Gate ánh xạ tất định cụm từ nghiệp vụ sang đúng symbol mã nguồn (mở rộng truy vấn explore và dành ô cuối của semantic cho định nghĩa đã khai báo) — hoàn toàn không gọi LLM." />

## Khi nào dùng Term và khi nào dùng Business Flow?

Một **term** (thuật ngữ) ánh xạ cụm từ người dùng gõ sang các tên symbol mà mã nguồn không trực tiếp dùng: từ vựng miền nghiệp vụ, ngôn ngữ khác (ví dụ tiếng Việt), hoặc tên gọi nội bộ. Khi câu hỏi chứa cụm từ đó, `explore` (cả CLI lẫn MCP) tự động bổ sung các symbol tương ứng và tìm kiếm như thể người gọi đã gõ chính xác tên symbol, còn `semantic` tìm bằng câu hỏi gốc và dành kết quả cuối cho định nghĩa của một symbol đã khai báo.

- **Dùng term** khi người dùng hỏi bằng từ ngữ không có trong code (_"những từ này chỉ đoạn code kia"_). Term thay đổi **nội dung `explore` tìm kiếm** và **kết quả cuối của `semantic`**.
- **Dùng business flow** khi người đọc đã tìm thấy code và cần biết toàn bộ các mốc thuộc cùng một hành vi (_"những phần này ghép thành một luồng nghiệp vụ"_). Cụm từ trong flow không thay đổi nội dung tìm kiếm.

Với hành vi được gọi bằng ngôn ngữ nghiệp vụ không trùng tên hàm/lớp, hãy khai báo **cả hai**: term giúp tìm ra điểm vào (`entry`), còn flow chỉ ra toàn bộ các phần còn lại của hành vi đó.

Trong [so sánh benchmark](../../../benchmark-comparison.md#terms) trên 84 cụm từ đã khai báo (168 truy vấn), việc bật term nâng tỷ lệ tìm trúng của `explore` từ **0.173** lên **0.964** trong khi các cụm từ flow chưa khai báo term giữ nguyên (**0.237**). Ở lần đo sau, top-5 của `semantic` chứa định nghĩa đã khai báo ở **0.851** số truy vấn đó, so với **0.012** khi không có term. Đáp án chính là tên đã khai báo, nên các số này cho thấy cơ chế, không phải độ chính xác với câu hỏi bất kỳ. Cả chỉ mục đồ thị lẫn mô hình embedding tiếng Anh đều không tự đoán từ vựng nội bộ — chỉ các cụm từ đã khai báo mới được bắc cầu.

## Điều kiện chuẩn bị

- **Dự án đã lập index**: Chạy `rem-graph init .` (xem [Bắt đầu nhanh](quick-start.md)) để có thể kiểm tra tên symbol trên index hiện tại.
- **Cụm từ thực tế**: Thu thập từ issue, PR, ticket hỗ trợ hoặc tài liệu nội bộ thay vì tự nghĩ ra từ đồng nghĩa.
- **Hướng dẫn tích hợp cho agent** _(tùy chọn)_: Chạy `rem-graph terms guide` bất cứ lúc nào để in quy tắc rút gọn mà coding agent đọc trước khi chỉnh sửa bảng thuật ngữ.

## Các bước thực hiện

### Bước 1: Tạo tệp `.rem-graph/terms.json`

Mặc định, RemGraph đọc `terms.json` trong thư mục index (`.rem-graph/terms.json`). Mỗi khóa trong `"terms"` là một cụm từ; giá trị là một tên symbol hoặc một mảng tên symbol.

```json
{
  "terms": {
    "sign up": ["EnrollmentService.enroll"],
    "pupil": ["StudentService", "enrollStudent"],
    "payment slip": "ReceiptService"
  }
}
```

**Nguyên tắc chọn tên symbol và cụm từ:**

- **Ưu tiên điểm vào dạng `Class.method`**: Trỏ vào nơi hành vi bắt đầu (controller action, command handler, job) — thường cũng là bước `entry` của business flow. `explore` sẽ tự lần theo các lời gọi từ đó. `semantic` chỉ hiện định nghĩa của tên có đúng một nơi định nghĩa, nên tên `method` trơ trọi mà nhiều class cùng có sẽ không được hiện.
- **Đặt tên quan trọng nhất lên đầu**: `semantic` chỉ hiện một định nghĩa, là tên đầu tiên đủ điều kiện và chưa có trong kết quả.
- **Tránh tên quá chung chung**: Các tên xuất hiện ở nhiều nơi (`create`, `save`, `handle`) sẽ kéo nhiễu từ các module không liên quan.
- **Ưu tiên cụm 2–3 từ mà mọi người thật sự nói**: Cụm dài hơn sẽ khớp ít cách hỏi hơn, còn một từ đơn phổ biến (`data`, `list`) dễ kích hoạt trên các truy vấn không liên quan và tốn thêm công tìm kiếm. Bỏ `a`, `an`, `the` khỏi cụm khai báo: câu hỏi có thể tự thêm chúng, nhưng nếu đã khai báo thì chúng trở thành bắt buộc (ngoại lệ: khi bật `ignore_diacritics = true`, `an` không được bỏ qua như từ nối).
- **Không khai báo từ đã có sẵn trong code**: Nếu code đã dùng `ReceiptService`, bạn không cần khai báo term cho `ReceiptService`.

**Kiểm chứng:** Đảm bảo tệp là JSON hợp lệ và nhỏ hơn 1 MiB (tệp lớn hơn hoặc symlink sẽ bị từ chối).

### Bước 2: Quản lý bảng thuật ngữ trong Git qua `config.toml` (tùy chọn)

Để review và lưu lịch sử phiên bản từ điển cùng mã nguồn, hãy đặt tệp trong repository (ví dụ `docs/rem-graph-terms.json`) và trỏ mục `[terms]` trong `.rem-graph/config.toml` tới tệp đó.

```toml
[app]
name = "my-project"

[terms]
# Đường dẫn tương đối từ thư mục gốc dự án. Đường dẫn tuyệt đối, `..` và symlink bị từ chối.
file = "docs/rem-graph-terms.json"
# So khớp bỏ qua dấu tiếng Việt hoặc ký tự có dấu (ví dụ "cafe" khớp "café").
ignore_diacritics = false
# Cho phép `explore` in ra danh sách term đã áp dụng cho truy vấn.
explore_note = false
```

Mọi chỉnh sửa trên `terms.json` có hiệu lực ngay ở lần truy vấn tiếp theo — không cần chạy `rem-graph sync`. Xem [Cấu hình](configuration.md) để biết toàn bộ khóa trong `config.toml`.

### Bước 3: Kiểm tra mọi symbol đã khai báo đều tồn tại

Một term vẫn được báo là đã áp dụng kể cả khi tên symbol đích không tồn tại trong index, vì vậy hãy kiểm chứng qua hai bước:

1. Tra cứu từng symbol trực tiếp để chắc chắn nó trỏ đúng định nghĩa mong muốn:

```bash
rem-graph search EnrollmentService.enroll -p .
```

2. Đồng bộ index và kiểm tra toàn bộ bảng thuật ngữ:

```bash
rem-graph sync . && rem-graph terms check -p .
```

`terms check` in một dòng cho mỗi tên symbol đã khai báo:

- `ok`: khớp duy nhất một định nghĩa (định nghĩa trong file test chỉ tính khi không có định nghĩa production).
- `ambiguous`: nhiều định nghĩa cùng khớp; các vị trí `file:line` sẽ được liệt kê (riêng `ambiguous` không làm lệch mã thoát).
- `missing`: không tìm thấy định nghĩa nào; lệnh thoát với mã khác 0.

Lệnh cũng thoát mã khác 0 nếu tệp không đọc được, có hai cụm từ chuẩn hóa trùng nhau, hoặc bảng chưa khai báo cụm từ nào.

### Bước 4: Kiểm thử term bằng câu hỏi thực tế

Chạy một câu hỏi nghiệp vụ thật bằng `semantic` hoặc `explore` để xác nhận cụm từ kích hoạt đúng và trả về đúng code:

```bash
rem-graph semantic "where is sign up handled" -p .
```

Trong kết quả `semantic`:

- Trường `terms` liệt kê `[{"phrase", "names"}]` cho biết term nào đã áp dụng (và trường `missing` nếu có symbol đích không tồn tại).
- Kết quả có `score` bằng 0 là định nghĩa do term chỉ tới; nó luôn đứng cuối.
- Các kết quả còn lại chỉ đến từ câu hỏi. Trường `matched` cho biết nội dung hoặc đường dẫn chứa những từ nào của câu hỏi.

Nếu không dùng semantic search, hãy bật `explore_note = true` dưới `[terms]` rồi chạy:

```bash
rem-graph explore "where is sign up handled" -p .
```

Cuối cùng, hãy thử hỏi lại câu tương tự **khi không có term**. Nếu đoạn code đúng đã đứng đầu kết quả, bạn có thể bỏ term đó để giữ bảng gọn nhẹ.

## Quy tắc so khớp cụm từ

Nắm rõ cách RemGraph so khớp cụm từ giúp tránh bỏ sót hoặc xung đột không mong muốn:

| Quy tắc                                            | Hành vi                                                                                                                                                                                             | Ví dụ                                                                  |
| -------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| Nguyên từ, đúng thứ tự, không phân biệt hoa thường | Các từ phải xuất hiện đúng thứ tự; từ đứng xung quanh không cản trở việc khớp.                                                                                                                      | `"where is sign up handled"` khớp `"sign up"`.                         |
| Biến thể tiếng Anh                                 | Cụm từ ≥ 2 từ khớp số nhiều (`-s`, `-es`, `-ies`) và dạng `-ing`/`-ed`. Từ đơn chỉ khớp số nhiều.                                                                                                   | `"refund order"` khớp `"refunded orders"`.                             |
| Từ nối ở giữa                                      | Tối đa 3 từ liên tiếp thuộc nhóm mạo từ / "to be" (`the`, `a`, `an`, `is`, `are`, `was`, `were`, `be`, `been`, `being`) có thể chen giữa. Khi bật `ignore_diacritics = true`, `an` không được tính. | `"refund order"` khớp `"refund the order"`.                            |
| Dạng bất quy tắc & đảo thứ tự                      | Không tự khớp dạng bất quy tắc hay đảo ngữ; hãy khai báo từng cách gọi mà đội ngũ sử dụng.                                                                                                          | `"enroll"` ≠ `"enrollment"`; `"order is refunded"` ≠ `"refund order"`. |
| Identifier là một từ nguyên khối                   | Tên định danh (`load_user`, `UserService.save`, `Store::put`) được tính là 1 từ, nên cụm từ không khớp vào bên trong nó.                                                                            | `"user"` không khớp bên trong `load_user`.                             |
| Ưu tiên khi chồng lấn                              | Cụm từ dài hơn (nhiều từ hơn) thắng, tiếp đến là độ sát chính tả (khớp nguyên văn → số nhiều → `-ing`/`-ed`), rồi vị trí xuất hiện sớm hơn.                                                         | `"cancel sign up"` ghi đè `"sign up"`.                                 |
| Bỏ dấu (diacritics)                                | Bật `[terms] ignore_diacritics = true` để khớp tiếng Việt không dấu hoặc ký tự có dấu.                                                                                                              | `"cafe"` khớp `"café"`.                                                |
| Ranh giới từ                                       | Từ được tách bằng khoảng trắng và dấu câu; văn bản không dùng khoảng trắng (tiếng Trung, Nhật, Thái) không tự khớp cụm con bên trong chuỗi liền.                                                    | Dùng cụm từ có khoảng trắng hoặc từ khóa tiếng Anh/mã nguồn.           |

## Xử lý sự cố thường gặp

| Hiện tượng                                                                     | Nguyên nhân                                                                                                                                                                                                 | Cách khắc phục                                                                                                                                 |
| ------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| Không có term nào hoạt động, nhưng truy vấn vẫn trả kết quả bình thường        | Chỉ một lỗi duy nhất (JSON sai cú pháp, khóa cấp cao lạ, cụm từ rỗng, hoặc tên symbol chứa khoảng trắng) sẽ tắt toàn bộ bảng thuật ngữ trên đường truy vấn; cảnh báo chỉ ghi ra `stderr` hoặc `daemon.log`. | Chạy `rem-graph terms check -p .` để xem lỗi cụ thể, sửa `terms.json`, rồi chạy lại `terms check`.                                             |
| Hai cụm từ trong `terms.json` đều không được áp dụng                           | Cả hai cụm từ chuẩn hóa ra cùng một chuỗi từ (ví dụ `"Sign-Up"` và `"sign up"`, `"café"` và `"cafe"` khi bật `ignore_diacritics = true`, hoặc khóa JSON trùng nhau).                                        | Xóa bản trùng hoặc tách rõ cụm từ, sau đó kiểm tra lại bằng `rem-graph terms check -p .`.                                                      |
| `explore` báo `Term "<phrase>" names <name>, which the index does not define.` | Symbol đích đã bị đổi tên, xóa hoặc gõ sai chính tả.                                                                                                                                                        | Chạy `rem-graph search <new-name> -p .` để tìm tên mới, cập nhật `terms.json`, và chạy `rem-graph terms check -p .`.                           |
| Cấu hình `[terms] file` bị bỏ qua kèm cảnh báo                                 | Đường dẫn là đường dẫn tuyệt đối, chứa `..`, là symlink, không phải tệp thường, hoặc lớn hơn 1 MiB.                                                                                                         | Dùng đường dẫn tương đối trong dự án trỏ tới tệp thường nhỏ hơn 1 MiB (ví dụ `file = "docs/rem-graph-terms.json"`).                            |
| `rem-graph node` không hiển thị nhãn term trên symbol                          | Cụm từ trỏ tới tên bị `ambiguous` (khớp nhiều định nghĩa).                                                                                                                                                  | Thu hẹp tên thành `Class.method` để khớp duy nhất một định nghĩa; `explore` vẫn dùng tên đó, còn `semantic` chỉ hiện định nghĩa khớp duy nhất. |

## Thực hành tốt nhất

- **Đưa bảng thuật ngữ vào Git** qua `[terms] file = "docs/rem-graph-terms.json"` để review thay đổi từ vựng cùng PR mã nguồn.
- **Chặn trôi lệch trong CI**: Thêm `rem-graph sync . && rem-graph terms check -p .` vào pipeline CI để phát hiện ngay symbol bị đổi tên hoặc xóa.
- **Theo dõi qua `rem-graph status`**: Cả `rem-graph status` và `rem_graph_status` đều tự động báo tình trạng thuật ngữ (ví dụ `Terms: 82 phrases, 2 names missing`), còn `rem-graph sync` sẽ in cảnh báo khi có khai báo bị hỏng.

## Bảng tra cứu nhanh

| Thao tác                                     | Lệnh / Đường dẫn                                 |
| -------------------------------------------- | ------------------------------------------------ |
| Tệp thuật ngữ mặc định                       | `.rem-graph/terms.json`                          |
| In hướng dẫn viết term cho agent             | `rem-graph terms guide`                          |
| Đồng bộ & kiểm tra toàn bộ bảng              | `rem-graph sync . && rem-graph terms check -p .` |
| Kiểm tra một tên symbol cụ thể               | `rem-graph search Class.method -p .`             |
| Xem term nào kích hoạt trong semantic search | `rem-graph semantic "YOUR_DOMAIN_QUESTION" -p .` |
| Kiểm tra sức khỏe bảng thuật ngữ             | `rem-graph status -p .`                          |

## Tài liệu liên quan

- [Tham chiếu CLI: `rem-graph terms` (English)](../../../cli.md#rem-graph-terms--query-terms)
- [Tham chiếu MCP: Query terms (English)](../../../mcp.md#query-terms)
- [Cấu hình](configuration.md)
- [So sánh benchmark: Terms (English)](../../../benchmark-comparison.md#terms)
