# Layer-Lens (Cô lập đa Worktree)

Cấp cho mỗi Git worktree và mỗi coding agent chạy song song một góc nhìn đồ thị mã nguồn cô lập theo nhánh chỉ trong vài giây — không cần nhân bản hàng gigabyte dữ liệu index.

<FlowDiagram kind="layer-lens-overview" locale="vi" aria-label="Cơ chế Layer-Lens của RemGraph dùng chung một root index trên nhánh main trong khi mỗi feature hoặc ticket worktree chỉ lưu phần delta nhỏ của riêng nhánh đó." caption="Một root index SQLite/FTS5 dùng chung trên main cấp dữ liệu cho các layer worktree con cô lập theo nhánh (8.1 s · delta 3.0 MiB)." />

## Vì sao cần Layer-Lens?

Khi nhiều kỹ sư hoặc AI agent làm việc đồng thời trên các `git worktree` khác nhau của một monorepo lớn, việc lập một bản index đầy đủ riêng cho từng worktree sẽ tốn hàng phút CPU và nhiều gigabyte ổ đĩa cùng RAM.

**Layer-Lens** coi mỗi nhánh Git là một **layer con (child layer)** xếp chồng lên một index dùng chung duy nhất nằm ở worktree gốc (`main` hoặc `master`):

- **Không cần build lại toàn bộ cho nhánh mới**: Layer con kế thừa toàn bộ những gì layer cha nhìn thấy và chỉ lưu phần thay đổi riêng trong worktree của nó.
- **Cô lập tuyệt đối theo nhánh**: Symbol thêm mới hoặc chỉnh sửa trong ticket worktree chỉ xuất hiện khi truy vấn trong worktree đó, không làm nhiễu worktree gốc hay các nhánh anh em.
- **Hỗ trợ chuỗi nhiều tầng**: Chuỗi `main` → `buffer/<feature>` → `ticket/<feature>/<id>` hoạt động hoàn toàn tự nhiên.
- **Chia sẻ segment vector**: Daemon phục vụ các child worktree đọc chung segment vector semantic của root (`vectorSource: "segment"`) thay vì nhân bản embedding trong bộ nhớ heap.

### Chi phí đo thực tế trên monorepo

Theo [so sánh benchmark](../../../benchmark-comparison.md#layers) trên một ticket worktree thay đổi 20 tệp (`ticket/feat/1`):

| Chỉ số                        | Root `init` (index đầy đủ) | Child `init --parent` |
| ----------------------------- | -------------------------- | --------------------- |
| Thời gian khởi tạo            | 261 s                      | **8.1 s**             |
| RAM đỉnh (Peak RSS)           | 1.4 GiB                    | **391 MiB**           |
| Dung lượng đĩa thêm vào store | 2,949 MiB                  | **3.0 MiB**           |
| Độ trễ `callers` p50          | 10 ms                      | **10 ms**             |
| `sync` khi không đổi (child)  | —                          | **1.5 s**             |

## Điều kiện chuẩn bị

- **Git worktree có nhánh rõ ràng**: Worktree phải đang đứng trên một nhánh (trạng thái detached `HEAD` bị từ chối; hãy tạo nhánh bằng `git switch -c <branch>`).
- **Worktree gốc sạch**: Worktree gốc trên `main` (hoặc `master`) phải đã chạy `rem-graph init` và có `git status` sạch (không có tệp chưa commit hoặc untracked) khi tạo layer con hoặc đồng bộ root lúc đang có layer con.

## Các bước thực hiện

### Bước 1: Lập index cho worktree gốc trên `main`

Khởi tạo root index dùng chung một lần duy nhất trong worktree đang checkout `main` (hoặc `master`):

```bash
rem-graph init ~/src/app
```

**Kiểm chứng:** Đảm bảo `git -C ~/src/app status --short` trống và `rem-graph status ~/src/app` in ra `OK (details: status -v | commands: --help)` (`status -v` in `Index is up to date`; `--json` trả về `"extractionStatus": "current"`).

### Bước 2: Tạo Git worktree và gắn layer con

Tạo worktree cho feature hoặc ticket, sau đó gắn nhánh đó vào layer cha bằng `init --parent`:

```bash
# 1. Tạo worktree mới trên một nhánh
git -C ~/src/app worktree add ~/src/app-ticket-1 -b ticket/feat/1

# 2. Gắn làm layer con của root index
rem-graph init ~/src/app-ticket-1 --parent ~/src/app
```

Tham số `<parent>` chấp nhận đường dẫn worktree hoặc tên nhánh. Nếu bỏ trống `<parent>` (`rem-graph init ~/src/app-t2 --parent`), RemGraph tự động gắn nhánh `ticket/<feature>/<id>` vào `buffer/<feature>` (khi layer buffer đó đã tồn tại trong lịch sử Git của ticket), còn mọi nhánh khác gắn vào `main` (hoặc `master`).

Lần đồng bộ đầu tiên của layer con chạy ngay lập tức. Từ đây, mọi lệnh `rem-graph sync`, `rem-graph explore`, `rem-graph callers`, daemon và các tool MCP chạy trong `~/src/app-ticket-1` đều tự động đọc và cập nhật trên layer cô lập của nhánh đó.

### Bước 3: Kiểm tra trạng thái layer và daemon

Dùng `rem-graph layers` để xem toàn cảnh kho chứa và `rem-graph status --json` (hoặc `-v` cho tóm tắt ngắn gọn) để xem chi tiết từng worktree:

```bash
# Liệt kê mọi layer, layer cha, trạng thái worktree, số tệp giữ riêng, pin và reanchorDue
rem-graph layers ~/src/app

# Xem metadata layer chi tiết của một child worktree (layerEpoch, pins, reanchorDue, vectorSource)
rem-graph status --json ~/src/app-ticket-1
```

Trong `status --json` của index phân tầng:

- `layerEpoch` cho biết epoch hiện tại; `pins` liệt kê `{branch, pin, epoch}` của từng layer tổ tiên (`epoch - pin` là độ lệch kể từ lúc ghim).
- `reanchorDue` báo hiệu nhánh con đã chứa commit sạch mới nhất mà layer cha vừa lập index và đã sẵn sàng re-anchor.
- `vectorSource` báo `segment` (dùng chung segment của root), `heap` hoặc `none`.
- `daemonRegion` xác định region daemon phục vụ worktree (`root` hoặc `buffer/<f>`), đi kèm `daemonLayers` và `syncQueue`.

### Bước 4: Re-anchor sau khi rebase hoặc merge từ nhánh cha

Layer con luôn đọc layer cha tại mốc đã ghim lúc khởi tạo. Sau khi bạn rebase nhánh lên `main` (hoặc merge `main` vào nhánh), các tệp mà `main` đã thay đổi sẽ bị tính như delta của nhánh con cho tới khi bạn **re-anchor**:

```bash
rem-graph sync --reanchor ~/src/app-ticket-1
```

`sync --reanchor` cập nhật mốc ghim lên trạng thái hiện tại của layer cha một cách nguyên tử, đồng bộ worktree một lần để layer con chỉ còn giữ thay đổi của riêng nó, và dọn các dòng dữ liệu cũ của cha mà không layer nào còn tham chiếu. Truy vấn song song chỉ thấy trạng thái trước hoặc sau, không bao giờ thấy trạng thái nửa chừng.

Để tự động re-anchor mỗi khi `reanchorDue` bật (kể cả khi watcher nền chạy), thêm mục `[layers]` vào `.rem-graph/config.toml` của index dùng chung:

```toml
[app]
name = "my-project"

[layers]
# "manual" (mặc định): chỉ re-anchor khi chạy `rem-graph sync --reanchor`
# "auto": tự động re-anchor lúc sync khi layer cha tiến lên một commit mà nhánh con đã chứa
reanchor = "auto"
```

### Bước 5: Gỡ hoặc dọn các layer đã hoàn tất

Khi ticket hoàn thành hoặc worktree đã bị xóa, gỡ bỏ layer mà không ảnh hưởng tới các nhánh khác:

```bash
# Gỡ layer từ một child worktree vẫn còn tồn tại
rem-graph uninit --force ~/src/app-ticket-1

# Gỡ layer khi worktree của nhánh đó đã bị xóa
rem-graph layers rm ticket/feat/1 -p ~/src/app

# Xem trước và dọn các nhánh đã xóa + nhánh lá đã merge vào nhánh cha
rem-graph layers prune --merged --dry-run -p ~/src/app
rem-graph layers prune --merged -p ~/src/app
```

Để chuyển một layer sang layer cha khác, chỉ cần chạy `rem-graph uninit --force <worktree>` rồi `rem-graph init <worktree> --parent <new-parent>`.

## Quy tắc vận hành & lưu ý với daemon dùng chung

- **Yêu cầu sạch trên root**: Khi đang có layer con, worktree gốc chỉ đồng bộ khi đang đứng ở `main`/`master` và `git status` hoàn toàn sạch (gồm cả tệp untracked). Nếu root bị bẩn, `rem-graph sync` thoát mã khác 0 kèm tối đa 10 đường dẫn chưa commit; truy vấn đọc vẫn tiếp tục phục vụ từ lần đồng bộ sạch gần nhất và watcher sẽ tự thử lại mỗi 30 giây.
- **Chuyển nhánh trong child worktree**: `git switch` tự chuyển sang layer của nhánh mới; nếu nhánh chưa có layer, lệnh sẽ nhắc chạy `rem-graph init --parent`.
- **Đang dở merge / rebase**: Quá trình sync tạm dừng không ghi dữ liệu khi Git đang giữa merge hoặc rebase; watcher tự thử lại mỗi 30 giây tới khi Git hoàn tất.
- **Build lại root**: Các lệnh `rem-graph index`, `init` build lại và `uninit` trên root bị từ chối khi còn layer con. Dùng `rem-graph init --drop-layers ~/src/app` nếu muốn dựng lại root, sau đó gắn lại từng nhánh con bằng `init --parent`.

## Xử lý sự cố thường gặp

| Hiện tượng                                                  | Nguyên nhân                                                                                | Cách khắc phục                                                                                                                                                |
| ----------------------------------------------------------- | ------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `init --parent` từ chối vì detached HEAD                    | Worktree đích không đứng trên nhánh có tên.                                                | Chạy `git switch -c <branch>` trong worktree rồi chạy lại `rem-graph init <worktree> --parent <root>`.                                                        |
| `init --parent` từ chối vì worktree đã có index riêng       | Đã tồn tại thư mục `.rem-graph/` độc lập trong child worktree.                             | Chạy `rem-graph uninit --force <worktree>` trước, sau đó gắn lại bằng `init --parent`.                                                                        |
| `rem-graph sync` trên root thoát mã khác 0 khi có layer con | Worktree gốc có tệp chưa commit/untracked hoặc không ở nhánh `main`/`master`.              | Commit, stash hoặc dọn các tệp được liệt kê (và chuyển về `main`/`master`), rồi chạy lại `rem-graph sync <root>`.                                             |
| `layers rm` từ chối xóa layer                               | Có layer cháu đang dựa trên layer này, hoặc một phiên region daemon đang mở trên nhánh đó. | Gỡ các layer con cháu trước hoặc đóng phiên đang dùng; nếu quá trình xóa bị ngắt giữa chừng (trạng thái `removing`), chạy `rem-graph layers prune -p <root>`. |
| Kết quả truy vấn nhắc chạy re-anchor sau khi rebase         | `reanchorDue` đang bật và `[layers] reanchor` đang để `"manual"` (mặc định).               | Chạy `rem-graph sync --reanchor <worktree>`, hoặc đặt `reanchor = "auto"` dưới `[layers]` trong `config.toml`.                                                |

## Bảng tra cứu nhanh

| Thao tác                                                     | Lệnh                                                   |
| ------------------------------------------------------------ | ------------------------------------------------------ |
| Khởi tạo root index dùng chung                               | `rem-graph init ~/src/app`                             |
| Gắn child worktree vào layer cha                             | `rem-graph init ~/src/app-ticket-1 --parent ~/src/app` |
| Tự động gắn `ticket/<f>/<id>` vào `buffer/<f>` (hoặc `main`) | `rem-graph init ~/src/app-t2 --parent`                 |
| Xem tất cả layer, pin & số dòng cũ đang giữ                  | `rem-graph layers ~/src/app`                           |
| Xem chi tiết trạng thái layer của worktree                   | `rem-graph status --json ~/src/app-ticket-1`           |
| Re-anchor layer con sau khi rebase / merge                   | `rem-graph sync --reanchor ~/src/app-ticket-1`         |
| Gỡ một child worktree layer                                  | `rem-graph uninit --force ~/src/app-ticket-1`          |
| Gỡ layer có worktree đã xóa                                  | `rem-graph layers rm <branch> -p ~/src/app`            |
| Dọn layer của nhánh đã xóa & đã merge                        | `rem-graph layers prune --merged -p ~/src/app`         |
| Dựng lại root và xóa toàn bộ child layers                    | `rem-graph init --drop-layers ~/src/app`               |

## Tài liệu liên quan

- [Tham chiếu CLI: `rem-graph init --parent` (English)](../../../cli.md#rem-graph-init---parent--child-layers-of-one-index)
- [Tham chiếu CLI: `rem-graph status` — layers (English)](../../../cli.md#rem-graph-status--layers)
- [Mô hình dữ liệu: Layered storage (English)](../../../data-model.md#layered-storage)
- [So sánh benchmark: Layers (English)](../../../benchmark-comparison.md#layers)
