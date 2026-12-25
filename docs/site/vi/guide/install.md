# Cài đặt

Trang này hướng dẫn cài đặt RemGraph, cập nhật lên bản mới và gỡ cài đặt hoàn toàn.

RemGraph là một tệp thực thi duy nhất có tên `rem-graph`. Các bản phát hành được công bố trên [GitHub Releases](https://github.com/HungNguyenThac/rem-graph/releases) cho Linux, macOS và Windows; gói không được phát hành trên crates.io.

## Linux và macOS

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.sh | sh
```

Script tự chọn gói lưu trữ phù hợp với nền tảng của bạn, từ chối tiếp tục nếu SHA-256 của gói không khớp với `SHA256SUMS` của bản phát hành, và cài `rem-graph` vào `$HOME/.local/bin`. Script cần `curl` hoặc `wget`, `tar`, và `sha256sum` hoặc `shasum`. Script không tự sửa shell profile của bạn: nếu thư mục đó chưa có trong `PATH`, script sẽ thông báo để bạn tự thêm.

Đặt biến `REM_GRAPH_INSTALL_DIR` nếu muốn cài vào thư mục khác.

## Windows

Trong PowerShell 5.1 trở lên:

```powershell
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/main/scripts/install.ps1 | iex
```

Script xác minh gói theo cùng cơ chế và cài `rem-graph.exe` vào `%LOCALAPPDATA%\Programs\rem-graph`. Script sẽ thêm thư mục này vào `PATH` của **người dùng** nếu chưa có; mở cửa sổ terminal mới để thay đổi có hiệu lực. Biến `REM_GRAPH_INSTALL_DIR` cũng đổi thư mục cài đặt ở đây.

Trong Git Bash, MSYS2 hoặc Cygwin, hãy dùng script PowerShell: script shell sẽ dừng và chỉ dẫn sang bản PowerShell.

## Mô hình tìm kiếm ngữ nghĩa (semantic)

Cả hai script cũng tải mô hình `minishlab/potion-code-16M-v2` (khoảng 32 MB, giấy phép MIT) từ Hugging Face tại một revision cố định để bổ sung embedding; đặt `REM_GRAPH_NO_MODEL=1` nếu muốn bỏ qua. Mô hình này là tùy chọn: không có nó, tìm kiếm ngữ nghĩa vẫn chạy bằng BM25 và xếp hạng của Semble. Mỗi tệp phải khớp SHA-256 ghi trong script; không có tệp nào được đặt vào thư mục đích cho tới khi mọi tệp đều khớp. Mô hình được lưu tại `${XDG_DATA_HOME:-$HOME/.local/share}/rem-graph/models/potion-code-16M-v2`, hoặc `%LOCALAPPDATA%\rem-graph\models\potion-code-16M-v2` trên Windows; đặt `REM_GRAPH_MODEL_PATH` để chọn thư mục khác.

Bước tải được bỏ qua nếu thư mục đó, hoặc bộ nhớ đệm Hugging Face (nơi các công cụ như Semble lưu sẵn), đã có bản đã xác minh. Nếu tải lỗi hoặc sai checksum, quá trình cài vẫn không bị dừng: script sẽ cảnh báo và `rem-graph` vẫn hoạt động không cần mô hình. Chạy lại script để thử lại. Mô hình cài bổ sung về sau sẽ được dùng từ lần `sync` kế tiếp.

**Gói thêm tùy chọn.** Chạy lại script với `REM_GRAPH_BLINK=1` để tải thêm `minishlab/blink-code-16M` (khoảng 64 MB), cũng được xác minh như trên, vào thư mục `blink-code-16M` cạnh mô hình mặc định. Khi đó RemGraph dùng mô hình này; xóa thư mục đó để quay lại. Vector của hai mô hình không so được với nhau, nên sau khi đổi hãy chạy `rem-graph index` ở từng dự án đã lập index. Trước lúc đó, tìm kiếm ở dự án ấy chạy bằng BM25 và `rem-graph status` sẽ báo rõ. `REM_GRAPH_MODEL_PATH` được ưu tiên hơn cả hai mô hình.

`rem-graph explore` và `rem-graph semantic` dùng mô hình để bổ sung độ tương đồng vector khi định vị code từ câu hỏi bằng ngôn ngữ tự nhiên. Khi không có mô hình (miễn là index có sẵn các semantic chunk), cả hai lệnh vẫn chạy BM25 kết hợp xếp hạng của Semble trên các chunk đã lập chỉ mục; chỉ khi đặt `REM_GRAPH_SEMANTIC=0` (hoặc truy vấn index chưa có chunk) hệ thống mới lùi về chế độ thuần đồ thị.

## Cài một phiên bản cụ thể

Cả hai script cài bản phát hành mới nhất trừ khi biến `REM_GRAPH_VERSION` chỉ định phiên bản cụ thể. Để việc cài đặt tái lập hoàn toàn, lấy script từ đúng tag đó:

```sh
curl -fsSL https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.sh \
  | REM_GRAPH_VERSION=vX.Y.Z sh
```

```powershell
$env:REM_GRAPH_VERSION = "vX.Y.Z"
irm https://raw.githubusercontent.com/HungNguyenThac/rem-graph/vX.Y.Z/scripts/install.ps1 | iex
```

## Tự tải gói lưu trữ

Mỗi bản phát hành có sáu gói lưu trữ, mỗi nền tảng một gói:

| Nền tảng            | Target                       | Định dạng |
| ------------------- | ---------------------------- | --------- |
| Linux x86_64        | `x86_64-unknown-linux-musl`  | `.tar.gz` |
| Linux ARM64         | `aarch64-unknown-linux-musl` | `.tar.gz` |
| macOS Intel         | `x86_64-apple-darwin`        | `.tar.gz` |
| macOS Apple Silicon | `aarch64-apple-darwin`       | `.tar.gz` |
| Windows x86_64      | `x86_64-pc-windows-msvc`     | `.zip`    |
| Windows ARM64       | `aarch64-pc-windows-msvc`    | `.zip`    |

Các bản dựng Linux được liên kết tĩnh nên không cần thư viện hệ thống. Giải nén và đưa `rem-graph` vào `PATH`.

Mỗi bản phát hành còn kèm `SHA256SUMS` và chứng thực build (build attestation) cho từng gói. Để kiểm tra nguồn gốc bản dựng:

```sh
sha256sum -c SHA256SUMS --ignore-missing
gh attestation verify rem-graph-X.Y.Z-x86_64-unknown-linux-musl.tar.gz \
  --repo HungNguyenThac/rem-graph \
  --signer-workflow HungNguyenThac/rem-graph/.github/workflows/release.yml \
  --deny-self-hosted-runners
```

## Biên dịch từ mã nguồn

Cần bộ công cụ Rust và trình biên dịch C (SQLite và các grammar ngôn ngữ được biên dịch từ mã nguồn):

```sh
cargo install --locked --git https://github.com/HungNguyenThac/rem-graph rem-graph-rs
```

Tên gói là `rem-graph-rs`; lệnh được cài ra là `rem-graph`. Repository khóa phiên bản Rust đã kiểm thử trong `rust-toolchain.toml`.

## Kiểm tra cài đặt

```sh
rem-graph --version
```

Nếu bạn dùng bộ hook cấp dự án được cài mặc định bởi `rem-graph install` (xem [Kết nối coding agent](agents.md)), hãy xác nhận thêm `node --version` chạy được; truyền `--no-hooks` nếu máy không cài Node.js.

## Cập nhật

Chạy lại script cài đặt. Script sẽ ghi đè tệp thực thi bằng bản phát hành mới nhất (hoặc bản nêu trong `REM_GRAPH_VERSION`) với cùng bước xác minh checksum, và giữ nguyên mô hình nếu vẫn khớp checksum. Với `cargo install`, chạy lại đúng lệnh `cargo install` như trên.

Một bản phát hành mới có thể thay đổi cách dựng index. Khi đó, `rem-graph status` sẽ báo index đã cũ và `rem-graph sync` sẽ dựng lại. Chỉ dùng `rem-graph index --force` khi một lệnh yêu cầu phục hồi index. Xem chi tiết tại [Tham chiếu CLI (English)](../../../cli.md#extraction-version-upgrades).

## Gỡ cài đặt

Gỡ các tệp RemGraph đã ghi trước, sau đó xóa tệp thực thi:

1. **Dừng tiến trình đang chạy.** `rem-graph http list` liệt kê các HTTP server nền kèm đường dẫn file log. Ghi lại đường dẫn log, dừng server bằng `rem-graph http stop <address>`, rồi xóa file log; server đã dừng sẽ không còn trong danh sách. Thoát các coding agent và trình soạn thảo đang dùng RemGraph để dừng MCP server của chúng.
2. **Gỡ thiết lập agent trong dự án.** Trong từng dự án đã cấu hình, chạy `rem-graph uninstall --target=auto --yes` để gỡ mục MCP cấp dự án, các hook, skill và khối RemGraph trong `AGENTS.md` / `CLAUDE.md` mà không đụng tới cấu hình toàn cục. Nếu bạn từng cài skill riêng, chạy thêm `rem-graph skill uninstall`.
3. **Xóa từng index.** `rem-graph uninit --force <project>` dừng tiến trình nền của dự án đó và xóa cơ sở dữ liệu cùng cấu hình. Thư mục `.rem-graph/` vẫn còn vài file trạng thái và các trail bạn đã lưu trong trình xem; xóa hẳn thư mục này nếu muốn dọn sạch.
4. **Xóa shell completion**, nếu bạn đã cài bằng `rem-graph completions <shell> --install`. Xóa file completion; với zsh và elvish, xóa thêm dòng bạn đã thêm vào cấu hình shell; với PowerShell, xóa thêm dòng đã thêm vào `Documents\WindowsPowerShell\Microsoft.PowerShell_profile.ps1` trong thư mục người dùng (hoặc file đặt trong `REM_GRAPH_PS_PROFILE`). Xem danh sách đường dẫn tệp tại [Tham chiếu CLI (English)](../../../cli.md#rem-graph-completions--shell-completions).
5. **Xóa các tệp bạn đã xuất theo yêu cầu:** log chẩn đoán ghi bằng `--debug-log <FILE>` và đồ thị xuất bằng `rem-graph export -o <FILE>` vẫn nằm ở vị trí bạn đã chọn.
6. **Xóa tệp thực thi:** `$HOME/.local/bin/rem-graph`, hoặc `rem-graph.exe` trong `%LOCALAPPDATA%\Programs\rem-graph` trên Windows, hoặc thư mục bạn đã chọn qua `REM_GRAPH_INSTALL_DIR`. Với `cargo install`, chạy `cargo uninstall rem-graph-rs`. Trên Windows, xóa thêm thư mục đó khỏi `PATH` người dùng.
7. **Xóa thư mục mô hình** mà script cài đặt đã tải (xem mục [Mô hình tìm kiếm ngữ nghĩa (semantic)](#mô-hình-tìm-kiếm-ngữ-nghĩa-semantic)).

Cả `uninstall` lẫn `uninit` đều không xóa tệp thực thi. Xem danh sách đầy đủ mọi tệp RemGraph ghi (kể cả tệp đăng ký nhỏ của các MCP server đang chạy trong thư mục trạng thái người dùng) tại [Dữ liệu và mạng](../privacy.md).
