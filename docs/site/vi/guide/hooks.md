# Guard Hooks cho Coding Agent

Giữ coding agent đi trên đồ thị mã nguồn tất định — chặn các lệnh `grep`/`rg` cấu trúc gây nhiễu, giới hạn lượt đọc file lớn kèm mục lục Markdown tự động, và duy trì kỷ luật viết diff tối giản trong suốt phiên làm việc.

## Vì sao RemGraph cài đặt hook ở cấp dự án?

Ngay cả khi đã kết nối MCP server, các phiên agent dài vẫn dễ trôi về thói quen chạy `rg` khắp `src/` hoặc đọc nguyên cả file 1.500 dòng. Bộ hook của RemGraph thực thi thói quen ưu tiên đồ thị ngay tại `PreToolUse` và đầu phiên — hoàn toàn **cấp dự án (project-local)**, không đụng cấu hình global và không cần cài gói npm ngoài.

Cả ba hook được cài tự động bằng `rem-graph install --yes --init` (bỏ qua bằng `--no-hooks`, gỡ sạch bằng `rem-graph uninstall --target=auto --yes`).

## Điều kiện chuẩn bị

- **Dự án đã lập index**: `search-method-guard` và `large-read-guard` chỉ kích hoạt khi thư mục gốc có `.rem-graph/rem-graph.db` hoặc `.rem-graph/layer.json`. Ngoài các dự án đã khởi tạo, mọi lời gọi công cụ đều đi qua ngay lập tức.
- **Node.js trên `PATH`**: Đảm bảo `node --version` chạy thành công. Các script hook là tệp `.mjs` tự đóng gói chỉ dùng module dựng sẵn của Node.js.

## Ba hook được cài đặt

### 1. `search-method-guard`

Chạy ở `PreToolUse` cho lệnh shell (`Bash` / `run_command` / `Shell`), `Grep` (`grep_search`), `rem_graph_explore` và `rem_graph_semantic`:

- **Tìm kiếm cấu trúc trên cây mã nguồn đã index**: Chặn `rg` / `grep` / `Grep` nhắm vào thư mục mã nguồn đã index và điều hướng sang `rem_graph_search`, `rem_graph_node`, `rem_graph_callers` hoặc `rem_graph_semantic` (`maxSnippetLines: 0`). Các tìm kiếm trên đuôi file chưa index (`.md`, `.json`, `.yaml`, `.yml`, `.toml`, `.txt`, `.log`, `.csv`, `.html`, `.css`, `.scss`), chuỗi literal hoặc tìm trong một tệp đã định vị sẵn vẫn được cho qua.
- **Lệnh xem file trong shell**: Áp dụng cùng ngưỡng dung lượng và outline Markdown như `large-read-guard` cho `cat`, `head`, `tail`, `less`, `more`, `nl` và `bat`.
- **Kiểm soát `rem_graph_explore`**: Chặn truy vấn 1 từ đơn (chuyển sang `rem_graph_node`, `rem_graph_callers` hoặc `rem_graph_impact`) và chuỗi >4 từ liệt kê symbol không phải câu hỏi (chuyển sang `rem_graph_node` với `symbols: [...]` tối đa 10 symbol trong một lần gọi).
- **Kiểm soát `rem_graph_semantic`**: Yêu cầu `maxSnippetLines: 0` (CLI: `--max-snippet-lines 0`) để semantic search định vị tệp trước rồi đọc có chọn lọc bằng `rem_graph_node`.

### 2. `large-read-guard`

Chạy ở `PreToolUse` cho `Read` (`read_file` / `view_file` trên Antigravity) đối với file code và Markdown trong repo:

| Hằng số                | Mặc định | Mục đích                                                      |
| ---------------------- | -------- | ------------------------------------------------------------- |
| `LARGE_READ_LINES`     | `250`    | Tệp vượt quá 250 dòng bắt buộc đọc theo slice có giới hạn.    |
| `MAX_READ_SLICE_LINES` | `200`    | Số dòng tối đa cho mỗi lát cắt đọc trên tệp lớn.              |
| `MAX_READ_CHARS`       | `25_000` | Giới hạn ký tự giúp chặn bảng quá rộng hoặc tệp nén minified. |

Khi agent cố đọc một tệp `.md` lớn vượt ngưỡng, `read.mjs` chạy:

```bash
rem-graph node <relPath> --symbols-only --strict -p <root>
```

trong giới hạn 1,5 giây và nhúng trực tiếp dàn ý tiêu đề Markdown cùng khoảng dòng vừa vặn kế tiếp vào thông báo từ chối, giúp agent nhảy thẳng tới đúng mục cần đọc.

### 3. `ponytail`

Hook kỷ luật code tự đóng gói (dựa trên `DietrichGebert/ponytail`, giấy phép MIT) chạy ở `SessionStart`, `UserPromptSubmit` (`PreInvocation` trên Antigravity, `beforeSubmitPrompt` trên Cursor) và `SubagentStart` (Claude Code):

- Thực thi thang ưu tiên tối giản (YAGNI → tái sử dụng helper sẵn có → stdlib → tính năng native → diff tối thiểu).
- **Tự chống trùng lặp (auto-dedupe)** nếu máy đã cài Ponytail global để không chèn trùng chỉ dẫn hệ thống.
- **Điều khiển trực tiếp**: chế độ mặc định là `full`; chuyển bất kỳ lúc nào qua `/ponytail lite`, `/ponytail full`, `/ponytail ultra`, hoặc tắt trong phiên bằng `stop ponytail` / `normal mode`.

## Tệp được cài theo từng client

`rem-graph install` cài hook gốc cho bốn hệ sinh thái và giữ nguyên toàn bộ hook cũng như MCP server khác của người dùng:

| Client                  | Tệp cấu hình hook       | Thư mục script             | Adapter / sự kiện                                                         |
| ----------------------- | ----------------------- | -------------------------- | ------------------------------------------------------------------------- |
| **Claude Code**         | `.claude/settings.json` | `.claude/hooks/rem-graph/` | Gốc (`PreToolUse`, `SessionStart`, `UserPromptSubmit`, `SubagentStart`)   |
| **Codex CLI**           | `.codex/hooks.json`     | `.codex/hooks/rem-graph/`  | Gốc (`PreToolUse`, `SessionStart`, `UserPromptSubmit`)                    |
| **Antigravity**         | `.agents/hooks.json`    | `.agents/hooks/rem-graph/` | `antigravity-adapter.mjs` (`PreToolUse`, `SessionStart`, `PreInvocation`) |
| **Cursor / Grok Build** | `.cursor/hooks.json`    | `.cursor/hooks/rem-graph/` | `cursor-adapter.mjs` (`sessionStart`, `beforeSubmitPrompt`, `preToolUse`) |

> **Lưu ý một lần cho Codex CLI:** Hãy trust thư mục dự án và chạy `/hooks` bên trong Codex để phê duyệt mã băm script trong `.codex/hooks.json`.

## Các lệnh cốt lõi

```bash
# Cài MCP, hooks, skill nhúng sẵn, hướng dẫn gốc và lập index trong một bước
rem-graph install --target=auto --yes --init

# Chỉ định rõ các client cần cài
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init

# Chỉ cài MCP + skill, bỏ qua hooks
rem-graph install --target=auto --no-hooks --yes

# Gỡ sạch toàn bộ mục MCP, hooks và skill do RemGraph quản lý
rem-graph uninstall --target=auto --yes
```

## Xử lý sự cố thường gặp

| Hiện tượng                                   | Nguyên nhân                                                          | Cách khắc phục                                                                                                              |
| -------------------------------------------- | -------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| Hook không kích hoạt sau `rem-graph install` | Dự án chưa được lập index hoặc phiên IDE/agent chưa khởi động lại.   | Chạy `rem-graph init .` (xác nhận có `.rem-graph/rem-graph.db` hoặc `.rem-graph/layer.json`) rồi khởi động lại phiên agent. |
| Hook báo lỗi `node: command not found`       | `node` chưa nằm trong `PATH` của phiên agent.                        | Cài Node.js (v18+) và đảm bảo `node --version` chạy được trong shell khởi chạy IDE/CLI.                                     |
| Codex CLI bỏ qua `.codex/hooks.json`         | Chưa phê duyệt hash của hook trong Codex.                            | Trust dự án và chạy `/hooks` trong Codex CLI để chấp thuận `.codex/hooks.json`.                                             |
| Guard đọc Markdown không hiện dàn ý          | Lệnh `rem-graph` không có trên `PATH` hoặc tệp không có tiêu đề nào. | Kiểm tra `rem-graph --version` trên `PATH`; tệp Markdown không có heading được tự động cho qua.                             |

## Tài liệu liên quan

- [Kết nối coding agent](agents.md)
- [Tham chiếu CLI: `rem-graph install` / `uninstall` (English)](../../../cli.md#rem-graph-install--uninstall--wire-up-ai-agents)
- [Tham chiếu MCP (English)](../../../mcp.md)
