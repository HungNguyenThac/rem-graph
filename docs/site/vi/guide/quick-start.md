# Bắt đầu nhanh

Trang này lập index cho một dự án nhỏ và thử chạy các câu hỏi cốt lõi mà RemGraph phục vụ, kèm đúng output bạn sẽ thấy.

Bạn cần cài đặt RemGraph trước ([Cài đặt](install.md)). Các lệnh bên dưới chạy tại thư mục dự án: `init` và `status` nhận dự án là tham số vị trí `.`, còn các lệnh truy vấn nhận qua `-p .`. Chúng hoạt động tương tự trên repository thật của bạn.

## Dự án mẫu

Các ví dụ dùng một ứng dụng cửa hàng TypeScript gồm bốn file. Tạo nó trong một thư mục trống để thực hành theo:

::: details Bốn file mã nguồn

`src/cart.ts`

```typescript
export interface Item {
  name: string;
  price: number;
  quantity: number;
}

export class Cart {
  private items: Item[] = [];

  add(item: Item): void {
    this.items.push(item);
  }

  subtotal(): number {
    return this.items.reduce((sum, item) => sum + item.price * item.quantity, 0);
  }
}
```

`src/pricing.ts`

```typescript
const DISCOUNTS: Record<string, number> = { SPRING: 0.1, MEMBER: 0.05 };

export function applyDiscount(amount: number, code?: string): number {
  const rate = code ? (DISCOUNTS[code] ?? 0) : 0;
  return roundCents(amount * (1 - rate));
}

export function tax(amount: number): number {
  return roundCents(amount * 0.08);
}

function roundCents(value: number): number {
  return Math.round(value * 100) / 100;
}
```

`src/checkout.ts`

```typescript
import { Cart } from "./cart";
import { applyDiscount, tax } from "./pricing";

export function checkout(cart: Cart, code?: string): number {
  const discounted = applyDiscount(cart.subtotal(), code);
  return discounted + tax(discounted);
}
```

`src/main.ts`

```typescript
import { Cart } from "./cart";
import { checkout } from "./checkout";

const cart = new Cart();
cart.add({ name: "notebook", price: 4.5, quantity: 2 });
cart.add({ name: "pen", price: 1.2, quantity: 3 });
console.log(checkout(cart, "SPRING"));
```

:::

## 1. Dựng index

```sh
cd shop
rem-graph init .
```

```text
Scanning files…
Initialized in /tmp/shop
Indexed 4 files
22 nodes, 40 edges in 94ms
```

`init` tạo thư mục `.rem-graph/` trong dự án và lập index mọi file nhận diện được. Các file bị `.gitignore` bỏ qua cùng các thư mục phụ thuộc và bản dựng như `node_modules` và `target` được bỏ qua. Thư mục index tạo mới có sẵn một `.gitignore` riêng nên bộ nhớ đệm cục bộ không xuất hiện trong `git status`. RemGraph không tự thêm tệp đó vào thư mục index đã tồn tại từ trước; trong trường hợp đó bạn tự thêm vào `.gitignore` của dự án.

## 2. Kiểm tra trạng thái

```sh
rem-graph status .
```

```text
OK (details: status -v | commands: --help)
```

`status` mặc định in ngắn gọn để tiết kiệm token cho coding agent. Truyền `-v` (`--verbose`) để xem đầy đủ thống kê index, phân bổ theo loại node/ngôn ngữ và danh sách file đang chờ cập nhật:

```sh
rem-graph status . -v
```

```text
RemGraph Status

Project: /tmp/shop

Index Statistics:
  Files:     4
  Nodes:     22
  Edges:     40
  DB Size:   0.35 MB
  Semantic:  4 of 4 files chunked
  Backend:   rusqlite - bundled SQLite
  Journal:   wal

  DB Path:   /tmp/shop/.rem-graph/rem-graph.db
  Daemon:    stopped

Nodes by Kind:
  class           1
  constant        2
  file            4
  function        4
  import          4
  interface       1
  method          2
  property        4

Files by Language:
  typescript      4

Index is up to date
```

`status --json` trả về cùng các thông tin đó cho script, bao gồm trạng thái index có mới nhất không và những file nào đã thay đổi từ lần dựng trước.

## 3. Đọc một symbol

```sh
rem-graph node applyDiscount -p .
```

````text
## applyDiscount (function)

**Location:** src/pricing.ts:3
**Signature:** `(amount: number, code?: string): number`

```typescript
3	export function applyDiscount(amount: number, code?: string): number {
4	  const rate = code ? (DISCOUNTS[code] ?? 0) : 0;
5	  return roundCents(amount * (1 - rate));
6	}
```
### Trail — rem_graph_node any of these to follow it (no Read needed)
**Calls →** src/pricing.ts: roundCents:12, DISCOUNTS:1
**Called by ←** src/checkout.ts: checkout:4, checkout.ts:1
````

`node` in ra mã nguồn của symbol kèm các hàm nó gọi và các nơi gọi nó để bạn tiếp tục lần theo dấu vết. Nếu truyền vào đường dẫn file thay vì tên symbol, lệnh sẽ in toàn bộ file có đánh số dòng cùng danh sách các file phụ thuộc vào nó. Đầu ra có định dạng Markdown vì cùng văn bản đó được gửi tới coding agent.

## 4. Hỏi về một khu vực mã nguồn

```sh
rem-graph explore "how does checkout compute the total" -p .
```

````text
## Exploration: how does checkout compute the total

Found 16 symbols across 4 files.

### Blast radius — what depends on these (update/verify before editing)

- `checkout` (src/checkout.ts:4) — 1 caller in `src/main.ts`; no tests found within 3 caller hops
- `DISCOUNTS` (src/pricing.ts:1) — 1 caller in `src/pricing.ts`; no tests found within 3 caller hops
- `Item` (src/cart.ts:1) — 2 callers in `src/cart.ts`; no tests found within 3 caller hops
- `applyDiscount` (src/pricing.ts:3) — 2 callers in `src/checkout.ts`; no tests found within 3 caller hops

### Source Code

> The code below is the **verbatim, current on-disk source** of these files — re-read from disk on this call and line-numbered, byte-for-byte identical to what the Read tool returns. It is NOT a summary, outline, or stale cache. Treat each block as a Read you have already performed: do not Read a file shown here.

#### src/checkout.ts — checkout.ts(file), checkout(function)

```typescript
1	import { Cart } from "./cart";
…
```
````

Đầu ra tiếp tục với mã nguồn của cả bốn file. `explore` nhận một câu hỏi hoặc danh sách tên, tìm các symbol liên quan, rồi trả về mã nguồn gom theo file, phạm vi phụ thuộc và các lời gọi giữa chúng. Đây là phiên bản dòng lệnh của `rem_graph_explore`, tool được coding agent gọi nhiều nhất.

## 5. Lần theo lời gọi và phạm vi ảnh hưởng

`search` tìm symbol theo tên, kết quả khớp nhất lên trước. `callers` và `callees` đi một bước theo chiều gọi hàm, còn `impact` lần theo caller của caller tới toàn bộ những nơi bị ảnh hưởng bởi một thay đổi, gom theo file:

::: code-group

```text [search]
$ rem-graph search applyDiscount -p .

Search Results for "applyDiscount":

function    applyDiscount
  src/pricing.ts:3
  (amount: number, code?: string): number

import      ./pricing
  src/checkout.ts:2
  import { applyDiscount, tax } from "./pricing";
```

```text [callers]
$ rem-graph callers applyDiscount -p .

Callers of "applyDiscount" (2):

applyDiscount (function) - src/pricing.ts:3

function    checkout
  src/checkout.ts:4

file        checkout.ts [imports]
  src/checkout.ts:1
```

```text [callees]
$ rem-graph callees checkout -p .

Callees of "checkout" (4):

checkout (function) - src/checkout.ts:4

function    applyDiscount
  src/pricing.ts:3

function    tax
  src/pricing.ts:8

method      subtotal
  src/cart.ts:14

class       Cart [references]
  src/cart.ts:7
```

```text [impact]
$ rem-graph impact applyDiscount -p .

Impact of changing "applyDiscount" - 4 affected symbols:

applyDiscount (function) - src/pricing.ts:3

src/checkout.ts
  function    checkout:4
  file        checkout.ts:1

src/main.ts
  file        main.ts:1

src/pricing.ts
  function    applyDiscount:3
```

:::

Mỗi lệnh trên đều hỗ trợ `--json` cho script.

## Bước tiếp theo

- [Kết nối coding agent](agents.md) để agent tự đặt các câu hỏi này.
- [Mở trình xem trình duyệt](viewer.md) để đọc cùng index đó ở dạng trực quan.
- [Giữ index luôn mới](keeping-current.md) trong lúc bạn chỉnh sửa code.
