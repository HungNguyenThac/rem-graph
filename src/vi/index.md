---
description: Tìm nơi gọi một hàm và xem phạm vi ảnh hưởng của thay đổi ngay trên máy.
pageClass: rg-home
aside: false
---

<script setup>
import BlueprintScene from "../.vitepress/theme/components/BlueprintScene.vue";
import HeroIsometricDemo from "../.vitepress/theme/components/HeroIsometricDemo.vue";
</script>

# RemGraph

**Khi bỏ màu terminal, hàm nào gọi `strip_ansi`?**

RemGraph lập index code ngay trên máy để developer tra cứu từ terminal và coding agent truy vấn cùng đồ thị đó qua MCP. Xem nhanh video minh họa kịch bản sử dụng đa agent (English), sau đó theo dấu một truy vấn có thể tự chạy lại trên Click 8.1.7 (`874ca2bc`) qua bốn trạm cố định trên cùng bản vẽ isometric 30°: **A** là Click 8.1.7 nguyên bản (`main`), còn **B** là worktree đối chiếu ở cùng commit có bản vá minh họa (không phải một bản phát hành của Click). Các cạnh hình thoi là đường nối giữa bốn trạm trên bản đồ, không phải cạnh gọi hàm.

[Cài đặt](#cài-đặt) · [Hướng dẫn cài đặt](../../docs/site/vi/guide/install.md) · [Đọc tài liệu](./docs/index.md) · [CLI (English)](../../docs/cli.md) · [MCP (English)](../../docs/mcp.md)

<HeroIsometricDemo />

## 1. Terms: bắt đầu bằng lời người dùng

<BlueprintScene
  scene="terms"
  alt="Trạm 1 (Terms): ở cả hai worktree A và B của Click 8.1.7, cụm plain terminal output đi qua Terms Gate và ánh xạ tới symbol strip_ansi tại src/click/_compat.py:485."
  caption="Tìm “văn bản không có màu terminal”? Ở cả hai worktree, cụm plain terminal output đều trỏ tới strip_ansi." />

Chạy `rem-graph explore 'plain terminal output' --max-files 1 -p A` (và lặp lại với `-p B`). Kết quả ở cả hai worktree đều bắt đầu bằng:

```text
Terms applied: "plain terminal output" → strip_ansi.
```

Cả A lẫn B đều trỏ tới symbol `strip_ansi` ở `src/click/_compat.py:485`. Tiếp theo, sang trạm Flows để kiểm tra thứ tự khai báo có khớp với lời gọi thật trong index hay không. [Cài đặt](#cài-đặt)

## 2. Flows: thứ tự khai báo có khớp với lời gọi thật?

<BlueprintScene
  scene="flows"
  alt="Trạm 2 (Flows): flow plain-output khai báo bước 1 [entry] unstyle ở src/click/termui.py:591 và bước 2 [logic] strip_ansi ở src/click/_compat.py:485. Worktree A ghi nhận Observed calls (index): 1 -> 2, còn worktree B không có cạnh gọi trực tiếp 1 -> 2."
  caption="Flow plain-output khai báo bước 1 unstyle và bước 2 strip_ansi; worktree A có cạnh gọi trực tiếp 1 -> 2 trong index, còn worktree B thì không." />

Chạy `rem-graph flows show plain-output -p A`, rồi đối chiếu với `-p B`:

- **Worktree A (`main`):** khai báo `1. [entry] unstyle` (`src/click/termui.py:591`) và `2. [logic] strip_ansi` (`src/click/_compat.py:485`), kèm dòng bằng chứng `Observed calls (index): 1 -> 2`.
- **Worktree B (`fixture/plain-output`):** cả hai bước khai báo vẫn còn, nhưng không có dòng `Observed calls (index): 1 -> 2`.

Sang trạm Layer-Lens để tìm caller trực tiếp của `strip_ansi` trong worktree B. [Cài đặt](#cài-đặt)

## 3. Layer-Lens: giữ nguyên đích, đối chiếu caller

<BlueprintScene
  scene="layer-lens"
  alt="Trạm 3 (Layer-Lens): symbol đích strip_ansi tại src/click/_compat.py:485 giữ nguyên cùng 10 symbol bị ảnh hưởng ở cả hai worktree, trong khi caller trực tiếp ở src/click/termui.py đổi từ unstyle:591 ở worktree A sang plain_terminal_text:603 ở worktree B."
  caption="Đích vẫn là strip_ansi. Trong termui.py, hàm gọi trực tiếp đổi từ unstyle ở A sang plain_terminal_text ở B." />

Chạy `rem-graph impact strip_ansi --depth 1 --file src/click/_compat.py -p A`, rồi đổi `-p A` thành `-p B`:

- **Giữ nguyên ở cả A và B:** symbol đích `strip_ansi` tại `src/click/_compat.py:485`, tổng cộng `10 affected symbols`.
- **Worktree A (`main`):** caller trực tiếp trong `src/click/termui.py` là `unstyle:591`.
- **Worktree B (`fixture/plain-output`):** caller trực tiếp trong `src/click/termui.py` là `plain_terminal_text:603`.

Depth 1 chỉ liệt kê các caller trực tiếp của `strip_ansi` và không kết luận rằng `unstyle` đã biến mất. [Cài đặt](#cài-đặt)

## 4. Toàn cảnh: chạy lại bằng CLI hay hỏi qua MCP?

<BlueprintScene
  scene="overview"
  alt="Trạm 4 (Toàn cảnh — CLI / MCP): hình thoi bốn trạm cố định nối Terms, Flows, Layer-Lens và CLI / MCP trên cùng bản vẽ isometric; agent đứng ở trạm CLI / MCP để mở lại flow plain-output qua rem-graph flows show plain-output -p B hoặc tool MCP rem_graph_flow."
  caption="Cả bốn trạm nằm trên cùng một bản vẽ: mở lại flow plain-output từ terminal qua CLI hoặc để agent truy vấn qua tool MCP rem_graph_flow." />

Cuối kết quả `impact` ở worktree B có sẵn tên flow và cách mở tiếp:

```text
- `plain-output` Remove terminal styling — step 2/2 [logic] strip_ansi
Whole flow: `rem_graph_flow` with `id` (CLI: `rem-graph flows show <id>`).
```

Đi tiếp bằng `rem-graph flows show plain-output -p B`, hoặc gọi tool MCP `rem_graph_flow` với `id: plain-output` trong worktree B (transcript T2 đã kiểm chứng ghi lại các lệnh CLI thực tế, không ghi một phiên MCP trực tiếp).

- [Tham chiếu CLI (English)](../../docs/cli.md)
- [Tham chiếu MCP (English)](../../docs/mcp.md)
- [Cài đặt](#cài-đặt)

## Cài đặt

Linux / macOS (tải binary và kiểm SHA-256):

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

Windows (PowerShell 5.1+):

```powershell
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

Hoặc cài từ mã nguồn bằng Cargo:

```sh
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
```

Bước tiếp theo: [Hướng dẫn cài đặt đầy đủ](../../docs/site/vi/guide/install.md) · [Bắt đầu nhanh](../../docs/site/vi/guide/quick-start.md) · [Kết nối coding agent](../../docs/site/vi/guide/agents.md) · [Đọc tài liệu](./docs/index.md)
