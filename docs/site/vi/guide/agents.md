# Kết nối coding agent

Trang này hướng dẫn cấp quyền cho coding agent hoặc trình soạn thảo truy vấn index của RemGraph qua MCP, và những câu hỏi agent có thể đặt.

RemGraph chạy như một MCP server. Agent đã được cấu hình sẽ hỏi các câu hỏi về cấu trúc mã nguồn bằng lời gọi tool thay vì tìm kiếm và đọc từng file một, và nhận lại mã nguồn liên quan cùng các lời gọi giữa chúng.

## Tự động ghi cấu hình

```sh
rem-graph install --yes
```

`install` tìm các agent đã cài trên máy và thêm một mục `rem-graph` vào cấu hình MCP của từng công cụ. Mục này khởi chạy `rem-graph serve --mcp`. Chạy lại lệnh sẽ cập nhật tại chỗ mà không đụng tới các MCP server khác trong cùng file.

Các agent và trình soạn thảo được hỗ trợ: Claude Code, Cursor, Codex CLI, opencode, Hermes Agent, Gemini CLI, Antigravity IDE, Kiro, Trae, Qoder, Zed, Zuno, VS Code (GitHub Copilot), GitHub Copilot CLI và JetBrains IDEs (GitHub Copilot).

| Nhu cầu                                                 | Lệnh                                             |
| ------------------------------------------------------- | ------------------------------------------------ |
| chọn agent cụ thể                                       | `rem-graph install --target=claude,cursor --yes` |
| ghi cấu hình riêng của dự án thay vì cấu hình toàn cục  | `rem-graph install --target=auto --local`        |
| xem cấu hình mà không ghi ra file                       | `rem-graph install --print-config cursor`        |
| cài cấu hình và lập index dự án hiện tại trong một bước | `rem-graph install --yes --init`                 |
| gỡ các mục cấu hình đã thêm                             | `rem-graph uninstall`                            |

Một số trình soạn thảo khởi chạy server từ ngoài thư mục dự án và không báo dự án nào đang mở. Kiro, Zed và VS Code đọc cấu hình toàn cục không gắn tên dự án, nên chỉ trả lời được cho index được truyền trong từng lời gọi. Với các công cụ đó, chạy `rem-graph init --target=<editor>` trong dự án để ghi mục cấp dự án có gắn tên dự án và bật tự động cập nhật. Cấu hình toàn cục của Cursor tự gắn thư mục đang mở. Xem danh sách tệp cấu hình của từng agent tại [Tham chiếu CLI (English)](../../../cli.md#rem-graph-install--uninstall--wire-up-ai-agents).

## Cài agent skill

```sh
rem-graph skill install
```

Skill là một tệp hướng dẫn ngắn cho biết khi nào agent nên dùng tool RemGraph nào. `rem-graph skill status` cho biết agent nào đã có skill và đã cập nhật chưa; `rem-graph skill update` làm mới skill sau khi nâng cấp.

## Tự cấu hình thủ công

Bất kỳ MCP client nào cũng có thể tự khởi chạy server:

```json
{
  "mcpServers": {
    "rem-graph": {
      "command": "rem-graph",
      "args": ["serve", "--mcp"]
    }
  }
}
```

Server giao tiếp MCP qua standard input và output. Để ghim server vào một dự án cố định bất kể client khởi chạy ở đâu, thêm `"-p", "/path/to/project"` vào `args`.

## Server trả lời cho dự án nào

Khi khởi chạy không có `-p`, server tìm dự án theo thứ tự:

1. thư mục gần nhất có index nằm tại hoặc phía trên thư mục làm việc hiện tại;
2. nếu không có và thư mục làm việc là gốc repository hoặc workspace, lấy duy nhất một dự án đã lập index bên dưới nó (chỉ khi có đúng một dự án);
3. workspace mà client thông báo khi kết nối, nếu workspace đó đã được lập index.

Nếu cả ba cách đều không xác định được dự án, mọi tool vẫn hoạt động nhưng mỗi lời gọi phải truyền tên dự án qua `projectPath`. Server không bao giờ tự đoán khi có nhiều dự án đã lập index. Xem [Tham chiếu MCP (English)](../../../mcp.md#project-resolution).

## Những câu hỏi agent có thể đặt

| Câu hỏi                           | Tool MCP             | Lệnh tương đương trên CLI         |
| --------------------------------- | -------------------- | --------------------------------- |
| Khu vực này hoạt động thế nào?    | `rem_graph_explore`  | `rem-graph explore "<question>"`  |
| Cho xem symbol hoặc file này      | `rem_graph_node`     | `rem-graph node <name>`           |
| Nó được định nghĩa ở đâu?         | `rem_graph_search`   | `rem-graph search <name>`         |
| Ai gọi nó?                        | `rem_graph_callers`  | `rem-graph callers <name>`        |
| Nó gọi những gì?                  | `rem_graph_callees`  | `rem-graph callees <name>`        |
| Sửa nó ảnh hưởng tới đâu?         | `rem_graph_impact`   | `rem-graph impact <name>`         |
| Đoạn code nào làm việc này?       | `rem_graph_semantic` | `rem-graph semantic "<question>"` |
| Flow nghiệp vụ này gồm bước nào?  | `rem_graph_flow`     | `rem-graph flows show <id>`       |
| Index có đang mới nhất không?     | `rem_graph_status`   | `rem-graph status`                |
| Những file nào đã được lập index? | `rem_graph_files`    | `rem-graph files`                 |
| Có vòng lặp import nào không?     | `rem_graph_check`    | `rem-graph check`                 |
| Xuất toàn bộ đồ thị               | `rem_graph_export`   | `rem-graph export`                |

Mặc định agent thấy sáu tool trong danh sách tool (`explore`, `node`, `search`, `callers`, `semantic` và `flow`); các tool còn lại vẫn gọi được. Đặt `REM_GRAPH_MCP_TOOLS` để tự chọn danh sách, ví dụ `REM_GRAPH_MCP_TOOLS=explore,node,search,callers,semantic,flow,impact`. Mọi tool đều chỉ đọc (read-only) và được gắn nhãn rõ, nên agent tuân thủ gợi ý MCP sẽ không hỏi xác nhận ghi.

## Chạy qua HTTP

Các trình soạn thảo ưu tiên HTTP, và môi trường phát triển từ xa qua SSH, có thể dùng giao thức streamable-HTTP:

```sh
rem-graph serve --http            # lắng nghe tại 127.0.0.1:8111
rem-graph serve --http --detach   # chạy nền
rem-graph http list               # liệt kê các HTTP server đang chạy
rem-graph http stop 127.0.0.1:8111
```

HTTP server không có xác thực. Nó chỉ lắng nghe trên máy cục bộ trừ khi bạn truyền địa chỉ khác bằng `--http-addr`; hãy giữ trên máy cục bộ hoặc tự đặt lớp kiểm soát truy cập phía trước. Xem [Tham chiếu MCP (English)](../../../mcp.md).

## Giữ câu trả lời luôn mới

Với mỗi dự án đã lập index mà server phục vụ, RemGraph khởi chạy hoặc kết nối vào một tiến trình nền duy nhất để theo dõi file và cập nhật index. Mọi agent và trình soạn thảo làm việc trên dự án đó đều dùng chung tiến trình này. Xem [Giữ index luôn mới](keeping-current.md).
