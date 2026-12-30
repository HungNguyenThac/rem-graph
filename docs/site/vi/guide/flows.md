# Luồng nghiệp vụ (Business Flows)

Khai báo một lần toàn bộ symbol, event, job, màn hình UI, tệp cấu hình và test tạo nên một hành vi nghiệp vụ thực tế — để mọi câu trả lời từ `explore`, `node`, `impact` và `semantic` tự động hiển thị trọn vẹn ngữ cảnh luồng chạy.

<FlowDiagram kind="business-flows" locale="vi" aria-label="Cách RemGraph liên kết các tệp JSON khai báo business flow với symbol đã lập index và kiểm chứng bước luồng trong CI." caption="Luồng nghiệp vụ khai báo nối điểm vào, event, UI và test với symbol thật — tự động kiểm chứng qua rem-graph flows check." />

## Phân biệt Business Flow và Project Term

Đồ thị lời gọi tĩnh đi theo import và lời gọi hàm trực tiếp, nhưng tính năng thực tế thường vượt qua những ranh giới mà đồ thị tĩnh không nhìn thấy: message bus, hàng đợi nền, interface được inject, giao diện UI, tệp cấu hình và test end-to-end. **Business flow** ghi lại các mốc đó một lần để lập trình viên hoặc agent kế tiếp mở rộng đúng luồng sẵn có thay vì viết trùng lặp.

- **Business flow** trả lời câu hỏi _"những phần nào khác thuộc cùng hành vi này?"_ sau khi người đọc đã tìm ra symbol hoặc gõ cụm từ của luồng.
- **Project term** trả lời câu hỏi _"những từ nghiệp vụ này trỏ tới symbol nào?"_ và thay đổi nội dung `explore` tìm kiếm cùng định nghĩa mà `semantic` hiện ở cuối.

Trường `phrases` của flow **không bao giờ** làm thay đổi nội dung tìm kiếm. Với mọi cụm từ nghiệp vụ không xuất hiện trong tên mã nguồn, hãy kết hợp flow với một [Project term](terms.md) trỏ vào bước `entry` của flow đó.

## Điều kiện chuẩn bị

- **Dự án đã lập index**: Chạy `rem-graph init .` (xem [Bắt đầu nhanh](quick-start.md)).
- **Ranh giới hành vi rõ ràng**: Chọn một hành vi cụ thể mà người dùng có thể yêu cầu thay đổi (ví dụ `"student-enrollment"`), không gom cả một tầng (`"services"`) hay cả module.
- **Hướng dẫn tích hợp cho agent** _(tùy chọn)_: Chạy `rem-graph flows guide` để in bộ quy tắc rút gọn mà coding agent đọc trước khi tạo hoặc nhập flow.

## Các bước thực hiện

### Bước 1: Tạo bản nháp khởi đầu từ điểm vào (`entry`)

Dùng `flows draft` với symbol điểm vào để lần theo các lời gọi tĩnh đã phân giải (mặc định `--depth 3`, tối đa 20 bước) và tự đoán vai trò (`role`) dựa trên đường dẫn và tên. `draft` chỉ in JSON ra stdout và không lưu tệp.

```bash
rem-graph flows draft EnrollmentController.create -p . --depth 3
```

Nếu có nhiều symbol trùng tên, truyền thêm `--file <path>` để phân biệt. Hãy rà soát kỹ bản nháp: xóa các helper dùng chung không đặc thù và bổ sung các điểm chuyển tiếp mà đồ thị tĩnh không thấy (event, queue, job, UI, cấu hình và test).

### Bước 2: Hoàn thiện tệp khai báo `<id>.json`

Mỗi flow là một tệp JSON tên `<id>.json` nằm trong `.rem-graph/flows/` (hoặc thư mục khai báo tại `[flows] dir` trong `config.toml`).

```json
{
  "id": "student-enrollment",
  "title": "Student enrollment",
  "description": "A student picks a course; the seat is checked, saved, announced.",
  "phrases": ["enroll a student", "sign up"],
  "related": ["group-enrollment"],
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

**Quy tắc cấu trúc (schema):**

- **Khóa cấp cao bắt buộc**: `id` (phải trùng tên tệp; chỉ chứa chữ cái, chữ số, `-`, `_`, `.` và không được bắt đầu bằng `.`), `title`, `description`, `steps`. Tùy chọn: `phrases`, `related`. Khóa lạ sẽ bị từ chối (flow đó bị bỏ qua trong khi các flow khác vẫn nạp bình thường).
- **Trường của mỗi step**: `role` kèm `symbol`, `file`, hoặc cả hai. Tùy chọn: `kind` (`method`, `class`, `component`...), `via` (mô tả cách luồng đi qua ranh giới phi tĩnh) và `note` (lưu ý ngắn nơi người mở rộng dễ làm sai).
- **Nhóm `role` chuẩn**: `entry`, `guard`, `logic`, `storage`, `event`, `job`, `ui`, `config`, `test`. Các `role` khác vẫn được chấp nhận kèm cảnh báo.
- **Loại bỏ helper dùng chung**: Không đưa logger, base repository hay config loader vào step — mọi câu trả lời chạm tới helper đó sẽ gán nhầm flow của bạn, trong khi mỗi câu trả lời chỉ hiển thị tối đa 3 flow.
- **Step chỉ khai báo `file`**: Gắn nhãn cho mọi symbol trong tệp đó; chỉ nên dùng cho file test, cấu hình hoặc template, không dùng cho file mã nguồn lớn.

### Bước 3: Nhập flow và quản lý phiên bản trong Git (tùy chọn)

Kiểm tra và lưu tệp vào thư mục flows bằng `flows import` (truyền `-` để đọc từ stdin; truyền `--force` để ghi đè flow đã tồn tại):

```bash
rem-graph flows import student-enrollment.json -p .
```

Để review flow trên pull request cùng mã nguồn, hãy đặt chúng trong một thư mục được Git theo dõi (ví dụ `docs/flows`) và khai báo `[flows]` trong `.rem-graph/config.toml`:

```toml
[app]
name = "my-project"

[flows]
# Đường dẫn tương đối từ thư mục gốc dự án. Đường dẫn tuyệt đối, `..` và symlink bị từ chối.
dir = "docs/flows"
```

Các lệnh con tra cứu, kiểm tra và nhập flow (`list`, `show`, `touched`, `check`, `import`) đều nhận `--dir <path>` để ghi đè `[flows] dir` trong CI (`flows guide` không nhận cờ nào; `flows draft` chỉ in JSON ra stdout mà không đọc hay ghi thư mục flows). Vì flow được đọc trực tiếp ở mỗi lần truy vấn, chỉnh sửa có hiệu lực ngay mà không cần chạy `rem-graph sync`.

### Bước 4: Kiểm chứng phân giải symbol và kiểm tra bộ khung hiển thị

Chạy quy trình kiểm tra 4 bước sau khi nhập hoặc sửa flow:

```bash
# 1. Đồng bộ index và kiểm tra toàn bộ step trên mọi flow
rem-graph sync . && rem-graph flows check -p .

# 2. Xem bộ khung đã phân giải (đầy đủ và rút gọn outline)
rem-graph flows show student-enrollment -p .
rem-graph flows show student-enrollment --outline -p .

# 3. Xác nhận symbol điểm vào hiển thị đúng flow
rem-graph node EnrollmentController.create -p .

# 4. Xác nhận cụm từ >= 2 từ mở đầu câu trả lời explore bằng các bước của flow
rem-graph explore "enroll a student" -p .
```

Mỗi step được phân giải sang một trong bốn trạng thái:

- `ok`: khớp duy nhất một định nghĩa (các overload trong cùng một tệp tính là một), hoặc tệp tồn tại đối với step chỉ có `file`.
- `moved`: không còn nằm ở `file` đã khai báo nhưng tồn tại duy nhất ở một nơi khác (được `flows check` báo cáo, không làm fail mã thoát).
- `ambiguous`: khớp nhiều định nghĩa (`flows check` thoát mã khác 0 và step không gắn nhãn).
- `missing`: không tìm thấy định nghĩa hoặc tệp (`flows check` thoát mã khác 0 và step không gắn nhãn).

Trạng thái `ok` chỉ đảm bảo tính duy nhất, không đảm bảo đúng ý định — hãy luôn đọc `flows show <id>` để xác nhận từng bước đúng vị trí và đúng thứ tự thực thi.

### Bước 5: Theo dõi trôi lệch và flow bị ảnh hưởng trong Git & CI

RemGraph không bao giờ tự sửa tệp khai báo flow. Sau khi refactor mã nguồn, hãy kiểm tra những flow nào bị chạm tới và liệu có step nào bị gãy không:

```bash
# Liệt kê các flow có tệp khai báo hoặc tệp chứa symbol thay đổi kể từ origin/main
rem-graph sync . && rem-graph flows touched -p . --base origin/main

# Chặn CI khi có step missing, ambiguous hoặc tệp JSON lỗi
rem-graph sync . && rem-graph flows check -p . --dir docs/flows
```

`flows touched` mặc định so sánh với `HEAD` (hoặc merge base với `--base <ref>`), tính cả tệp chưa commit và untracked, và luôn thoát mã `0` để hỗ trợ review. Nếu cần xem toàn bộ caller/phụ thuộc tĩnh ngoài các step đã khai báo, hãy dùng `rem-graph impact`.

## Cách Business Flows hiển thị trong CLI và MCP

Sau khi khai báo, flow tự động xuất hiện trong các công cụ mà agent vốn đang gọi:

| Công cụ / Lệnh                    | Cách hiển thị flow                                                                                                                                                                                                                                                                                                                                                   |
| --------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `rem_graph_explore` / `explore`   | Khi câu hỏi chứa cụm từ flow **từ 2 từ trở lên**, câu trả lời **mở đầu** bằng khối `### Flows this question names` (tối đa 2 flow, ưu tiên cụm dài nhất, giới hạn ~1/5 dung lượng câu trả lời) liệt kê từng bước kèm `path:line`, `via` và `note` trước mọi khối mã nguồn. Cụm 1 từ hoặc symbol thuộc flow xuất hiện ở mục kết `### Business flows` (tối đa 3 flow). |
| `rem_graph_flow`                  | Đọc trực tiếp khai báo flow: bỏ trống `id` và `query` để liệt kê mọi flow cùng tình trạng step; truyền `query` để lọc (tự động trả thẳng bộ khung step của flow khớp nhất trong 1 lượt khi rõ ràng, kèm tối đa 5 flow liên quan); truyền `id` để xem đầy đủ (`detail: "full"`, mặc định) hoặc rút gọn (`detail: "outline"`, bỏ `note` và signature).                 |
| `rem_graph_node` / `node`         | Tự thêm mục `### Business flows` khi symbol đang xem là một step hợp lệ của flow.                                                                                                                                                                                                                                                                                    |
| `rem_graph_impact` / `impact`     | Thêm mục `### Business flows` (và thêm trường `flows` trong `impact --json`).                                                                                                                                                                                                                                                                                        |
| `rem_graph_semantic` / `semantic` | Thêm mảng `flows` (`[{"id", "title", "steps", "phrase"}]`) và `moreFlows` nếu bị rút gọn.                                                                                                                                                                                                                                                                            |
| `rem_graph_status` / `status`     | In dòng tổng hợp tình trạng (ví dụ `Flows: 55, 1 step missing`).                                                                                                                                                                                                                                                                                                     |

## Xử lý sự cố thường gặp

| Hiện tượng                                                               | Nguyên nhân                                                                                                   | Cách khắc phục                                                                                                           |
| ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `flows check` báo lỗi `ambiguous` ở một step                             | Tên symbol trần (như `create`) khớp nhiều định nghĩa trong index.                                             | Ghi rõ `Class.method` (hoặc `Module::fn`) và/hoặc thêm `"file": "path/to/file"` cho step.                                |
| `flows check` báo `moved`                                                | Symbol đã được di chuyển sang tệp khác trong khi step vẫn giữ đường dẫn `"file"` cũ.                          | Cập nhật trường `"file"` sang vị trí mới rồi chạy lại `rem-graph flows check -p .`.                                      |
| Một tệp flow JSON bị bỏ qua mà truy vấn không báo lỗi                    | Tệp sai cú pháp JSON, có khóa lạ, hoặc `id` không khớp tên tệp `<id>.json`.                                   | Chạy `rem-graph flows check -p .` để xem lỗi cụ thể và sửa lại JSON đúng schema.                                         |
| Hỏi bằng cụm từ trong `phrases` trên `explore` nhưng không tìm thấy code | Trường `phrases` của flow không thay đổi truy vấn tìm kiếm — nó chỉ gắn khối mô tả flow.                      | Thêm một [Project term](terms.md) ánh xạ cụm từ đó sang symbol `entry` của flow.                                         |
| `flows show <id> --outline --json` báo lỗi                               | `--outline` là chế độ hiển thị rút gọn cho người đọc và không kết hợp với `--json`.                           | Dùng `rem-graph flows show <id> --json` cho dữ liệu có cấu trúc (hoặc gọi MCP `rem_graph_flow` với `detail: "outline"`). |
| `flows touched` liệt kê step trong `unresolvedSteps`                     | Symbol của step đang ở trạng thái `missing` và không khai báo `file`, nên không xác định được ảnh hưởng diff. | Sửa symbol bị thiếu bằng `rem-graph flows check -p .` trước rồi chạy lại `flows touched`.                                |

## Thực hành tốt nhất

- **Tập trung vào các mốc chính**: Ghi lại các điểm chuyển tiếp quan trọng theo thứ tự thực thi (đặc biệt là event, queue, job, UI, cấu hình và test) thay vì mọi hàm nội bộ. Nếu flow quá dài khó review, hãy tách biến thể thành flow riêng và nối qua `related`.
- **Viết `note` thật ngắn gọn**: Khi khối mở đầu của `explore` chạm ngưỡng ~1/5 dung lượng, flow quá dài sẽ bị cắt `via` và `note` trước khi cắt các step cuối.
- **Ghép cặp với Term cho cụm từ ngoài code**: Mọi cụm từ nghiệp vụ trong `phrases` không xuất hiện trong tên code đều nên có một dòng tương ứng trong `terms.json` trỏ vào bước `entry`.

## Bảng tra cứu nhanh

| Thao tác                               | Lệnh / Đường dẫn                                                      |
| -------------------------------------- | --------------------------------------------------------------------- |
| Thư mục flows mặc định                 | `.rem-graph/flows/<id>.json`                                          |
| In hướng dẫn viết flow cho agent       | `rem-graph flows guide`                                               |
| Tạo bản nháp flow từ symbol điểm vào   | `rem-graph flows draft Class.method -p . --depth 3`                   |
| Nhập / ghi đè tệp JSON flow            | `rem-graph flows import flow.json -p . [--force]`                     |
| Liệt kê tất cả flow và tình trạng step | `rem-graph flows list -p .`                                           |
| Xem bộ khung đầy đủ / rút gọn          | `rem-graph flows show <id> -p . [--outline]`                          |
| Kiểm tra toàn bộ flow (cổng CI)        | `rem-graph sync . && rem-graph flows check -p . --dir docs/flows`     |
| Kiểm tra các flow bị chạm bởi git diff | `rem-graph sync . && rem-graph flows touched -p . --base origin/main` |

## Tài liệu liên quan

- [Tham chiếu CLI: `rem-graph flows` (English)](../../../cli.md#rem-graph-flows--declared-business-flows)
- [Tham chiếu MCP: Business flows in answers (English)](../../../mcp.md#business-flows-in-answers)
- [Từ điển thuật ngữ (Terms Gate)](terms.md)
- [Cấu hình](configuration.md)
