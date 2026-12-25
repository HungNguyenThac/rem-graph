# Guard Hooks cho Coding Agent

Giữ coding agent đi trên đồ thị mã nguồn tất định — hướng các lệnh `grep`/`rg` cấu trúc gây nhiễu về đồ thị, giới hạn lượt đọc file lớn kèm mục lục Markdown tự động, và duy trì kỷ luật viết diff tối giản trong suốt phiên làm việc.

<FlowDiagram kind="agent-hooks" locale="vi" aria-label="Cách bộ guard hook cấp dự án của RemGraph chặn và điều hướng tool call của agent trên Claude Code, Codex, Cursor và Antigravity." caption="Ba hook cấp dự án (search-method-guard, large-read-guard, ponytail) điều hướng agent dùng RemGraph MCP, đọc theo lát cắt giới hạn và giữ diff tối giản." />

## Vì sao RemGraph cài đặt hook ở cấp dự án?

Ngay cả khi đã kết nối MCP server, các phiên agent dài vẫn dễ trôi về thói quen chạy `rg` khắp `src/` hoặc đọc nguyên cả file 1.500 dòng. Bộ hook của RemGraph thực thi thói quen ưu tiên đồ thị ngay tại `PreToolUse` và đầu phiên — hoàn toàn **cấp dự án (project-local)**, không đụng cấu hình global và không cần cài gói npm ngoài.

Cả ba hook được cài tự động bằng `rem-graph install --yes --init` (bỏ qua bằng `--no-hooks`, gỡ sạch bằng `rem-graph uninstall --target=auto --yes`).

## Điều kiện chuẩn bị

- **Dự án đã lập index**: `search-method-guard` và `large-read-guard` chỉ kích hoạt khi thư mục gốc có `.rem-graph/rem-graph.db` hoặc `.rem-graph/layer.json`. Ngoài các dự án đã khởi tạo, mọi lời gọi công cụ đều đi qua ngay lập tức.
- **Node.js trên `PATH`**: Đảm bảo `node --version` chạy thành công. Các script hook là tệp `.mjs` tự đóng gói chỉ dùng module dựng sẵn của Node.js.

## Ba hook được cài đặt

### 1. `search-method-guard`

Chạy ở `PreToolUse` cho lệnh shell (`Bash` / `run_command` / `Shell`), `Grep` (`grep_search`), `rem_graph_explore` và `rem_graph_semantic`:

Hook áp dụng đúng chiến lược trong phần `initialize` instructions của MCP server: tìm và lần theo mã đã index bằng RemGraph trước, shell sau. Lời nhắc nêu **một** lệnh gọi cần thực hiện, điền sẵn từ chính lệnh đó:

| Lệnh đang tìm                                    | Lệnh gọi được gợi ý                                                                                                       |
| ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------- |
| Nhiều từ thường (một quy trình hoặc một hành vi) | `rem_graph_flow` (`detail: "outline"`) nếu dự án có khai báo flow; không khớp rõ hoặc không có flow: `rem_graph_semantic` |
| Một symbol, có hoặc không có từ khác đi kèm      | `rem_graph_callers`, hoặc `rem_graph_search` để lấy vị trí                                                                |
| Một khai báo, một từ hoặc một tên tệp            | `rem_graph_search`                                                                                                        |
| 2–4 tên hoặc vế `a\|b`, hoặc một thư mục         | `rem_graph_explore`                                                                                                       |
| Một tệp mã nguồn hoặc một khoảng dòng            | `rem_graph_node` với đúng tệp và khoảng dòng đó, hoặc một batch `symbols` khi có nhiều tệp                                |

- **Bị nhắc trên mã đã index**: `rg`, `grep` đệ quy, `git grep` và công cụ `Grep` trên thư mục hoặc glob; `find`, `rg --files`, `git ls-files` và `ls` trên thư mục; `cat`, `head`, `tail`, `less`, `more`, `nl`, `bat`, `sed` và `awk` in ra tệp mã nguồn, hoặc glob gồm các tệp đó, **bất kể kích thước**. `git diff` toàn repo và `git diff -U` lớn hơn 5 cũng bị nhắc.
- **Để cho shell**: chuỗi literal (`rg -F` với một cụm từ hoặc mã viết hoa, hoặc mọi lệnh `rg -F` chỉ in tên tệp hay số đếm, hoặc được pipe sang `head`/`tail` tối đa 80 dòng), cũng là đường dự phòng khi RemGraph không tìm thấy; tìm trong tệp đã định vị; đuôi tệp RemGraph không index, thư mục không chứa mã nguồn, và `find` theo dotfile hoặc tên đầy đủ không có đuôi (`Makefile`); `ls` trên tệp cụ thể, `ls -d` và thư mục gốc của dự án; mã nguồn được lọc qua `rg`/`grep`/`wc`; và lệnh tra cứu đứng sau một lệnh sửa mã nguồn đã index trong cùng dòng lệnh, vì lúc đó index đã cũ. Bước kiểm tra thư mục có mã nguồn hay không đọc tối đa 2.000 mục; cây lớn hơn được coi là có mã nguồn.
- **Lệnh ghép**: trên client từ chối lệnh, khi một phần tra cứu trong lệnh dài bị nhắc, thông báo nói rõ chưa có gì được chạy để agent gửi lại phần còn lại.
- **`rem_graph_explore`**: một tên đơn chuyển sang `rem_graph_node` hoặc `rem_graph_callers`; hơn bốn tên chuyển sang một batch `rem_graph_node`. Câu hỏi bằng ngôn ngữ nào cũng đi qua.
- **`rem_graph_semantic`**: chỉ trả vị trí, nên `maxSnippetLines` khác `0` (CLI: `--max-snippet-lines`) bị nhắc; đọc các tên nó trả về bằng một batch `rem_graph_node`.
- **Markdown** in qua shell tuân theo `large-read-guard`.

#### Lời gọi bị nhắc được xử lý ra sao

- **Claude Code và Codex**: không từ chối gì. Lời gọi vẫn chạy, lời nhắc đi kèm kết quả. Chỉ sửa input trong hai trường hợp: lệnh chỉ gồm `cat`, `less`, `more`, `nl` hoặc `bat` in một tệp đã index dài hơn 250 dòng sẽ chạy thành `rem-graph node <file> --symbols-only` (chỉ khi `rem-graph` có trên `PATH`); và `rem_graph_semantic` bị bỏ `maxSnippetLines`. Hook không giới hạn độ dài output của lệnh tìm kiếm.
- **Glob không có ngoặc kép (chỉ Claude Code)**: zsh huỷ cả lệnh khi glob không khớp tệp nào, ví dụ `grep --include=*.ts`. Hook thêm ngoặc cho từ dạng `--flag=glob` và cho mẫu đứng sau `find -name`, `rg -g` hoặc `grep --include`, rồi để lệnh chạy. Hook không đưa ra quyết định quyền, nên lệnh đã sửa vẫn được kiểm quyền như thường.
- **Cursor / Grok Build và Antigravity**: lời gọi bị từ chối kèm cùng lời nhắc, vì giao thức hook của hai client này không có cách nào được ghi trong tài liệu để gắn lời nhắc vào lời gọi được cho chạy.

### 2. `large-read-guard`

Chạy ở `PreToolUse` cho `Read` (`read_file` / `view_file` trên Antigravity) đối với file code và Markdown trong repo:

| Hằng số                | Mặc định | Mục đích                                                      |
| ---------------------- | -------- | ------------------------------------------------------------- |
| `LARGE_READ_LINES`     | `250`    | Tệp vượt quá 250 dòng bắt buộc đọc theo slice có giới hạn.    |
| `MAX_READ_SLICE_LINES` | `200`    | Số dòng tối đa cho mỗi lát cắt đọc trên tệp lớn.              |
| `MAX_READ_CHARS`       | `25_000` | Giới hạn ký tự giúp chặn bảng quá rộng hoặc tệp nén minified. |

Trên Claude Code và Codex, `Read` bị nhắc vẫn chạy nhưng được cắt cho vừa hai giới hạn (giữ nguyên `offset`), lời nhắc đi kèm; yêu cầu vốn đã vừa thì chạy nguyên văn. Trên Cursor và Antigravity thì bị từ chối. Với file code, lời nhắc chỉ tới một batch `rem_graph_node` nếu đã biết symbol, tới bản đồ symbol của tệp (`symbolsOnly: true`) nếu chưa biết, và đưa sẵn lệnh `Read` có giới hạn để dùng trước khi `Edit`.

`AGENTS.md`, `CLAUDE.md` và `GEMINI.md` là phần bắt buộc đọc trước: được đọc trọn, tối đa `MAX_READ_CHARS`.

Với **mọi tệp khác** có đuôi `.md`/`.mdx`/`.markdown`, không rỗng và có ít nhất một tiêu đề, lệnh `Read` không giới hạn dòng sẽ bị nhắc kèm outline Markdown bất kể số dòng: `read.mjs` chạy

```bash
rem-graph node <relPath> --symbols-only --strict -p <root>
```

trong giới hạn 1,5 giây và nhúng dàn ý tiêu đề, lệnh `rem_graph_node` để đọc từng mục và khoảng dòng vừa vặn kế tiếp vào lời nhắc, giúp agent nhảy thẳng tới đúng mục cần đọc. Các tệp Markdown không có tiêu đề chỉ không bị nhắc khi nằm trong hạn mức (`<= 250` dòng và `<= 25.000` ký tự), và vẫn phải đọc theo lát cắt có giới hạn nếu vượt ngưỡng.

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
# Cài MCP, hooks, hướng dẫn gốc gọn nhẹ và lập index trong một bước
rem-graph install --target=auto --yes --init

# Chỉ định rõ các client cần cài
rem-graph install --target=claude,antigravity,codex,grok-build --yes --init

# Chỉ cài MCP + hướng dẫn gốc gọn nhẹ, bỏ qua hooks
rem-graph install --target=auto --no-hooks --yes

# Gỡ sạch toàn bộ mục MCP, hooks và skill do RemGraph quản lý
rem-graph uninstall --target=auto --yes
```

## Xử lý sự cố thường gặp

| Hiện tượng                                   | Nguyên nhân                                                          | Cách khắc phục                                                                                                                                                                                                               |
| -------------------------------------------- | -------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Hook không kích hoạt sau `rem-graph install` | Dự án chưa được lập index hoặc phiên IDE/agent chưa khởi động lại.   | Chạy `rem-graph init .` (xác nhận có `.rem-graph/rem-graph.db` hoặc `.rem-graph/layer.json`) rồi khởi động lại phiên agent.                                                                                                  |
| Hook báo lỗi `node: command not found`       | `node` chưa nằm trong `PATH` của phiên agent.                        | Cài Node.js (v18+) và đảm bảo `node --version` chạy được trong shell khởi chạy IDE/CLI.                                                                                                                                      |
| Codex CLI bỏ qua `.codex/hooks.json`         | Chưa phê duyệt hash của hook trong Codex.                            | Trust dự án và chạy `/hooks` trong Codex CLI để chấp thuận `.codex/hooks.json`.                                                                                                                                              |
| Guard đọc Markdown không hiện dàn ý          | Lệnh `rem-graph` không có trên `PATH` hoặc tệp không có tiêu đề nào. | Kiểm tra `rem-graph --version` trên `PATH`; tệp Markdown không có tiêu đề chỉ đi qua không kèm dàn ý khi nằm trong hạn mức (`<= 250` dòng và `<= 25.000` ký tự) và vẫn yêu cầu đọc theo lát cắt có giới hạn nếu vượt ngưỡng. |

## Tài liệu liên quan

- [Kết nối coding agent](agents.md)
- [Tham chiếu CLI: `rem-graph install` / `uninstall` (English)](../../../cli.md#rem-graph-install--uninstall--wire-up-ai-agents)
- [Tham chiếu MCP (English)](../../../mcp.md)
