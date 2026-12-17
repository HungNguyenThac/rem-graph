# Kết nối coding agent

Trang này hướng dẫn cấp quyền cho coding agent hoặc trình soạn thảo truy vấn index của RemGraph qua MCP, và những câu hỏi agent có thể đặt.

<FlowDiagram kind="agentic-mcp-worktrees" locale="vi" aria-label="Cách nhiều coding agent kết nối với RemGraph qua MCP cục bộ (stdio hoặc HTTP) trên index dùng chung và các worktree tách biệt." caption="Các coding agent truy vấn RemGraph tất định qua MCP cục bộ (stdio hoặc HTTP loopback) — không tải mã lên đám mây." />

RemGraph chạy như một MCP server. Agent đã được cấu hình sẽ hỏi các câu hỏi về cấu trúc mã nguồn bằng lời gọi tool thay vì tìm kiếm và đọc từng file một, và nhận lại mã nguồn liên quan cùng các lời gọi giữa chúng.

## Tự động ghi cấu hình

```sh
rem-graph install --yes --init
```

`install` chỉ chạy ở phạm vi **project-local** (không bao giờ chạm tới cấu hình toàn cục của người dùng như `~/.claude.json` hay `~/.gemini/config/mcp_config.json`; cờ `--global` bị từ chối). Trong một bước, lệnh sẽ tự phát hiện các agent đã cài và ghi:

1. **Cấu hình MCP** (`rem-graph serve --mcp`) cho từng agent hỗ trợ cấu hình MCP theo dự án.
2. **Các hook cấp dự án** (bật mặc định; truyền `--no-hooks` để bỏ qua): `search-method-guard`, `large-read-guard` và `ponytail` (tự khép kín, tự động chống trùng lặp nếu Ponytail đã được cài toàn cục) cho **Claude Code** (`.claude/`), **Antigravity** (`.agents/`), **Codex** (`.codex/`) và **Cursor / Grok Build** (`.cursor/`, `--target=cursor` hoặc `--target=grok-build`).
3. **Skill authoring/khôi phục tuỳ chọn** (`--with-skill`, tắt mặc định): ghi `SKILL.md`, `references/{layers,queries,vocabulary}.md` và `.rem-graph-skill.json` vào thư mục skill của dự án cho từng target (việc tra cứu mã nguồn hằng ngày đã có hướng dẫn `initialize` của MCP đảm nhiệm).
4. **Hướng dẫn ở thư mục gốc dự án:** tạo mới hoặc cập nhật khối hướng dẫn RemGraph có đánh dấu trong cả `<project>/AGENTS.md` và `<project>/CLAUDE.md` mà vẫn giữ nguyên toàn bộ nội dung người dùng tự viết.
5. **Index của dự án** (khi truyền `--init`): dựng `.rem-graph/` để các truy vấn và hook hoạt động ngay lập tức.

Các agent và trình soạn thảo được hỗ trợ: Claude Code, Cursor / Grok Build (`cursor`, `grok-build`, `grokbuild`, `grok`), Codex CLI, opencode, Hermes Agent, Gemini CLI, Antigravity IDE, Kiro, Trae, Qoder, Zed, Zuno, VS Code (GitHub Copilot), GitHub Copilot CLI và JetBrains IDEs (GitHub Copilot). Vì `rem-graph install` chỉ chạy ở phạm vi project-local (`--global` bị từ chối), các công cụ chỉ hỗ trợ cấu hình toàn cục (**Hermes Agent**, **GitHub Copilot CLI** và **JetBrains IDEs**) sẽ bị `rem-graph install` bỏ qua và cần đăng ký MCP thủ công trong tệp cấu hình cấp người dùng.

| Nhu cầu                                                        | Lệnh                                                                          |
| -------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| cài MCP, hook, hướng dẫn gốc gọn nhẹ và lập index trong 1 bước | `rem-graph install --target=auto --yes --init`                                |
| chọn cụ thể các agent                                          | `rem-graph install --target=claude,antigravity,codex,grok-build --yes --init` |
| cài thêm SKILL.md authoring/khôi phục (tuỳ chọn)               | `rem-graph install --target=auto --with-skill --yes`                          |
| bỏ qua phần cài đặt hook                                       | `rem-graph install --target=auto --no-hooks --yes`                            |
| xem đoạn cấu hình MCP mà không ghi ra file                     | `rem-graph install --print-config cursor`                                     |
| gỡ thiết lập của dự án (MCP, hook, skill, khối hướng dẫn gốc)  | `rem-graph uninstall --target=auto --yes`                                     |

Chạy lại `install` sẽ cập nhật tại chỗ mà vẫn giữ nguyên các MCP server khác và các hook do người dùng tự tạo. Với các trình soạn thảo khởi chạy MCP server từ ngoài thư mục dự án (Kiro, Zed, VS Code, Cursor / Grok Build, Trae, Qoder), bản cài cục bộ tự động ghim `--path <project>`. Xem đường dẫn tệp của từng agent tại [Tham chiếu CLI (English)](../../../cli.md#rem-graph-install--uninstall--wire-up-ai-agents).

## Quy trình cài đặt từng bước cho AI agent

Làm theo đúng trình tự sau khi được yêu cầu cài đặt và cấu hình RemGraph trong một repository:

### Bước 1 — Kiểm tra hoặc cài đặt tệp thực thi `rem-graph`

```sh
rem-graph --version
```

Nếu `rem-graph` chưa có trên `PATH`, cài đặt trước (xem [Cài đặt](install.md)):

- **macOS / Linux:** `curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh`
- **Windows (PowerShell):** `irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex`

Xác nhận `rem-graph --version` in ra phiên bản semver và `node --version` chạy thành công (cần Node.js cho các hook cấp dự án).

### Bước 2 — Chạy lệnh thiết lập một bước từ thư mục gốc repository

```sh
rem-graph install --target=auto --yes --init
```

Để chỉ định rõ các client cụ thể (ví dụ khi thiết lập repo cho cả nhóm trước khi mọi agent được mở trên máy):

```sh
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init
```

### Bước 3 — Kiểm chứng index, hook, skill và hướng dẫn gốc

1. **Tình trạng index:**
   ```sh
   rem-graph status .
   ```
   Xác nhận đầu ra `OK (details: status -v | commands: --help)` (truyền `-v` hoặc `--json` khi cần số lượng đầy đủ `fileCount`/`nodeCount`/`edgeCount` hoặc các trường cấu trúc khác; các hook `read` và `search` guard chỉ kích hoạt khi đã có `.rem-graph/rem-graph.db` hoặc `.rem-graph/layer.json`).
2. **Trạng thái skill (nếu bạn có truyền `--with-skill`):**
   ```sh
   rem-graph skill status
   ```
   Xác nhận skill đã cài ở trạng thái `up to date` cho từng target.
3. **Hook trên ổ đĩa:**
   - **Claude Code:** `.claude/settings.json` có các mục `PreToolUse`, `SessionStart`, `UserPromptSubmit`, `SubagentStart` trỏ tới `.claude/hooks/rem-graph/`.
   - **Antigravity:** `.agents/hooks.json` có `rem-graph-search-guard`, `rem-graph-read-guard`, `rem-graph-ponytail` trỏ tới `./hooks/rem-graph/`.
   - **Codex:** `.codex/hooks.json` có `PreToolUse`, `SessionStart`, `UserPromptSubmit` trỏ tới `.codex/hooks/rem-graph/`.
   - **Cursor / Grok Build:** `.cursor/hooks.json` (`version: 1`) có `sessionStart`, `beforeSubmitPrompt`, `preToolUse` trỏ tới `.cursor/hooks/rem-graph/`.
4. **Hướng dẫn gốc:** Xác nhận cả `<project>/AGENTS.md` và `<project>/CLAUDE.md` đều chứa khối `<!-- REM_GRAPH_START -->` … `<!-- REM_GRAPH_END -->`.

### Bước 4 — Hoàn tất kích hoạt một lần theo từng client

- **Codex CLI:** Tin cậy (trust) dự án và chạy `/hooks` bên trong Codex để phê duyệt mã hash trong `.codex/hooks.json`.
- **Antigravity IDE / CLI:** Antigravity chỉ đọc MCP server từ cấu hình cục bộ của máy (`~/.gemini/config/mcp_config.json`, hoặc đường dẫn cũ `~/.gemini/antigravity/mcp_config.json`), nên `rem-graph install` cố ý không sửa file này và chỉ cài `.agents/hooks.json` trong dự án (truyền `--with-skill` nếu cần cài thêm `.agents/skills/rem-graph/SKILL.md`). Nếu `rem-graph` chưa được đăng ký toàn cục cho Antigravity, thêm một lần vào `mcpServers` trong `~/.gemini/config/mcp_config.json` (không thêm trường `type`):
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
- **Mọi client:** Khởi động lại phiên làm việc của agent/IDE để nạp MCP server và các hook mới.

## Quản lý agent skill riêng

`SKILL.md` authoring/khôi phục là tuỳ chọn (truyền `--with-skill` cho `rem-graph install` hoặc chạy `rem-graph skill install`). Dùng các lệnh con `skill` riêng khi cần cài đặt, kiểm tra hoặc làm mới skill sau khi nâng cấp `rem-graph`:

```sh
rem-graph skill install --yes
rem-graph skill status
rem-graph skill update --dry-run --diff
rem-graph skill update
```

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

| Câu hỏi                                   | Tool MCP             | Lệnh tương ứng trên dòng lệnh          |
| ----------------------------------------- | -------------------- | -------------------------------------- |
| Khu vực này hoạt động ra sao?             | `rem_graph_explore`  | `rem-graph explore "<câu hỏi>"`        |
| Hiển thị symbol hoặc file này             | `rem_graph_node`     | `rem-graph node <tên>`                 |
| Nó được định nghĩa ở đâu?                 | `rem_graph_search`   | `rem-graph search <tên>`               |
| Ai đang gọi nó?                           | `rem_graph_callers`  | `rem-graph callers <tên>`              |
| Nó gọi tới những gì?                      | `rem_graph_callees`  | `rem-graph callees <tên>`              |
| Sửa nó sẽ ảnh hưởng tới đâu?              | `rem_graph_impact`   | `rem-graph impact <tên>`               |
| Đoạn code nào làm việc này?               | `rem_graph_semantic` | `rem-graph semantic "<câu hỏi>"`       |
| Hành vi nghiệp vụ này gồm những bước nào? | `rem_graph_flow`     | `rem-graph flows show <id>`            |
| Index có đang mới nhất không?             | `rem_graph_status`   | `rem-graph status` (`-v` xem chi tiết) |
| Những file nào đã được lập index?         | `rem_graph_files`    | `rem-graph files`                      |
| Có vòng lặp import nào không?             | `rem_graph_check`    | `rem-graph check`                      |
| Xuất toàn bộ đồ thị mã nguồn              | `rem_graph_export`   | `rem-graph export`                     |

Mặc định agent nhìn thấy năm tool cốt lõi trong danh sách tool (`explore`, `node`, `search`, `callers` và `semantic`), và tự động có thêm `flow` khi dự án mặc định khai báo ít nhất một flow; các tool còn lại vẫn có thể gọi bình thường. Đặt `REM_GRAPH_MCP_TOOLS` để tự chọn danh sách, ví dụ `REM_GRAPH_MCP_TOOLS=explore,node,search,callers,semantic,flow,impact`. Mọi tool đều là chỉ đọc (read-only) và được gắn cờ tương ứng, nên các agent tuân thủ gợi ý MCP sẽ không hỏi xác nhận lại.

## Qua HTTP

Các trình soạn thảo ưu tiên HTTP và môi trường phát triển từ xa qua SSH có thể dùng giao thức streamable-HTTP:

```sh
rem-graph serve --http            # lắng nghe trên 127.0.0.1:8111
rem-graph serve --http --detach   # tương tự nhưng chạy nền
rem-graph http list               # liệt kê các HTTP server đang chạy
rem-graph http stop 127.0.0.1:8111
```

HTTP server không có xác thực. Mặc định server chỉ lắng nghe trên máy cục bộ trừ khi bạn truyền địa chỉ khác bằng `--http-addr`; hãy giữ ở máy cục bộ hoặc tự đặt lớp kiểm soát truy cập phía trước. Xem [Tham chiếu MCP (English)](../../../mcp.md).

## Giữ câu trả lời luôn mới

Với mỗi dự án đã lập index mà server phục vụ, RemGraph khởi chạy hoặc kết nối vào một tiến trình nền để theo dõi file và cập nhật index. Mọi agent và trình soạn thảo trên cùng dự án đều dùng chung tiến trình này. Xem [Giữ index luôn mới](keeping-current.md).
