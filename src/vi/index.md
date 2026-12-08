---
description: Đồ thị mã nguồn xác định trên máy, từ điển thuật ngữ, luồng nghiệp vụ và Layer-Lens tách nhánh cho developer và coding agent.
pageClass: rg-home
aside: false
---

<script setup>
import HomeHero from "../.vitepress/theme/components/HomeHero.vue";
import ArchitectureShowcase from "../.vitepress/theme/components/ArchitectureShowcase.vue";
import BlueprintScene from "../.vitepress/theme/components/BlueprintScene.vue";
import LayerLensCompare from "../.vitepress/theme/components/LayerLensCompare.vue";
</script>

<HomeHero
  locale="vi"
  install-anchor="#cài-đặt"
  install-guide-href="/vi/docs/guide/install"
  docs-href="/vi/docs/"
  cli-href="/en/docs/reference/cli"
  mcp-href="/en/docs/reference/mcp"
  tagline="Đồ thị mã nguồn trên máy, từ điển thuật ngữ và Layer-Lens tách nhánh."
  subtitle="Phân tích repo một lần bằng tree-sitter vào SQLite/FTS5 cục bộ để developer tra cứu qua CLI và coding agent truy vấn cùng đồ thị qua MCP — không gọi LLM và cô lập từng worktree."
  install-cta="Cài đặt RemGraph"
  docs-cta="Đọc tài liệu"
  install-guide-label="Hướng dẫn cài đặt"
  cli-label="CLI (English)"
  mcp-label="MCP (English)" />

<ArchitectureShowcase />

<section class="rg-walkthrough-intro" aria-labelledby="walkthrough-heading">
  <p class="rg-section-eyebrow">VÍ DỤ CLI &amp; MCP TỰ CHẠY LẠI ĐƯỢC · CLICK 8.1.7 (874ca2bc)</p>
  <h2 id="walkthrough-heading" class="rg-section-title">Khi bỏ màu terminal, hàm nào gọi <code>strip_ansi</code>?</h2>
  <p class="rg-section-desc">
    Mọi kết quả dưới đây trích từ lần chạy CLI thực tế trên Click 8.1.7 nguyên bản (<strong>Worktree A · <code>main</code></strong>) đối chiếu với worktree cùng commit có bản vá minh họa (<strong>Worktree B · <code>fixture/plain-output</code></strong>). Các cạnh hình thoi là đường nối trạm trên bản đồ, không phải cạnh gọi hàm.
  </p>
</section>

<div class="rg-step-card">

### 1. Terms: bắt đầu bằng lời người dùng

<BlueprintScene
  scene="terms"
  alt="Trạm 1 (Terms): ở cả hai worktree A và B của Click 8.1.7, cụm plain terminal output đi qua Terms Gate và ánh xạ tới symbol strip_ansi tại src/click/_compat.py:485."
  caption="Tìm “văn bản không có màu terminal”? Ở cả hai worktree, cụm plain terminal output đều trỏ tới strip_ansi." />

Chạy `rem-graph explore 'plain terminal output' --max-files 1 -p A` (và lặp lại với `-p B`). Kết quả ở cả hai worktree đều bắt đầu bằng:

```text
Terms applied: "plain terminal output" → strip_ansi.
```

Cả A lẫn B đều trỏ tới symbol `strip_ansi` ở `src/click/_compat.py:485`. Tiếp theo, sang trạm Flows để kiểm tra thứ tự khai báo có khớp với lời gọi thật trong index hay không. [Cài đặt](#cài-đặt)

</div>

<div class="rg-step-card">

### 2. Flows: thứ tự khai báo có khớp với lời gọi thật?

<BlueprintScene
  scene="flows"
  alt="Trạm 2 (Flows): flow plain-output khai báo bước 1 [entry] unstyle ở src/click/termui.py:591 và bước 2 [logic] strip_ansi ở src/click/_compat.py:485. Worktree A ghi nhận Observed calls (index): 1 -> 2, còn worktree B không có cạnh gọi trực tiếp 1 -> 2."
  caption="Flow plain-output khai báo bước 1 unstyle và bước 2 strip_ansi; worktree A có cạnh gọi trực tiếp 1 -> 2 trong index, còn worktree B thì không." />

Chạy `rem-graph flows show plain-output -p A`, rồi đối chiếu với `-p B`:

- **Worktree A (`main`):** khai báo `1. [entry] unstyle` (`src/click/termui.py:591`) và `2. [logic] strip_ansi` (`src/click/_compat.py:485`), kèm dòng bằng chứng `Observed calls (index): 1 -> 2`.
- **Worktree B (`fixture/plain-output`):** cả hai bước khai báo vẫn còn, nhưng không có dòng `Observed calls (index): 1 -> 2`.

Sang trạm Layer-Lens để tìm caller trực tiếp của `strip_ansi` trong worktree B. [Cài đặt](#cài-đặt)

</div>

<div class="rg-step-card">

### 3. Layer-Lens: giữ nguyên đích, đối chiếu caller

<LayerLensCompare
  locale="vi"
  alt="Trạm 3 (Layer-Lens): symbol đích strip_ansi tại src/click/_compat.py:485 giữ nguyên cùng 10 symbol bị ảnh hưởng ở cả hai worktree, trong khi caller trực tiếp ở src/click/termui.py đổi từ unstyle:591 ở worktree A sang plain_terminal_text:603 ở worktree B."
  caption="Đích vẫn là strip_ansi. Trong termui.py, hàm gọi trực tiếp đổi từ unstyle ở A sang plain_terminal_text ở B." />

Chạy `rem-graph impact strip_ansi --depth 1 --file src/click/_compat.py -p A`, rồi đổi `-p A` thành `-p B`:

- **Giữ nguyên ở cả A và B:** symbol đích `strip_ansi` tại `src/click/_compat.py:485`, tổng cộng `10 affected symbols`.
- **Worktree A (`main`):** caller trực tiếp trong `src/click/termui.py` là `unstyle:591`.
- **Worktree B (`fixture/plain-output`):** caller trực tiếp trong `src/click/termui.py` là `plain_terminal_text:603`.

Depth 1 chỉ liệt kê các caller trực tiếp của `strip_ansi` và không kết luận rằng `unstyle` đã biến mất. [Cài đặt](#cài-đặt)

</div>

<div class="rg-step-card">

### 4. Toàn cảnh: chạy lại bằng CLI hay hỏi qua MCP?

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

</div>

<section class="rg-install-section">
  <p class="rg-section-eyebrow">CÀI ĐẶT NHANH</p>

## Cài đặt

<div class="rg-install-grid">
<div class="rg-install-card">

### Linux / macOS

Tải binary và kiểm SHA-256:

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

</div>
<div class="rg-install-card">

### Windows (PowerShell 5.1+)

Tải binary và kiểm SHA-256:

```powershell
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

</div>
<div class="rg-install-card">

### Cargo (từ mã nguồn)

Biên dịch trực tiếp từ Git với phụ thuộc khóa phiên bản:

```sh
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
```

</div>
</div>

<div class="rg-next-grid">
  <a class="rg-next-card" href="/vi/docs/guide/install">
    <strong>Hướng dẫn cài đặt đầy đủ</strong>
    <span>Kiểm SHA-256, mô hình ngữ nghĩa cục bộ và khóa phiên bản.</span>
  </a>
  <a class="rg-next-card" href="/vi/docs/guide/quick-start">
    <strong>Bắt đầu nhanh</strong>
    <span>Lập index dự án đầu tiên và chạy explore, callers, impact.</span>
  </a>
  <a class="rg-next-card" href="/vi/docs/guide/agents">
    <strong>Kết nối coding agent</strong>
    <span>Cấu hình MCP cho Claude Code, Cursor, Zed, Codex, Copilot, Kiro.</span>
  </a>
  <a class="rg-next-card" href="/vi/docs/">
    <strong>Đọc tài liệu</strong>
    <span>Xem hướng dẫn, tham chiếu CLI / MCP, kiến trúc và benchmark.</span>
  </a>
</div>

</section>
