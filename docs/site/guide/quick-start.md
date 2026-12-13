# 快速开始

本页为一个小项目建立索引，演示 RemGraph 擅长回答的问题，并给出你应当看到的输出。

开始前请先安装 RemGraph（见[安装](install.md)）。下面的命令都在项目目录中运行：`init` 和 `status` 用位置参数 `.` 指定项目，查询命令用 `-p .` 指定。在你自己的仓库中用法相同。

## 示例项目

示例使用一个由四个文件组成的 TypeScript 小商店。如需跟着操作，请在一个空目录中创建这些文件：

::: details 四个文件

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

## 1. 建立索引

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

`init` 在项目中创建 `.rem-graph/`，并索引它能识别的所有文件。`.gitignore` 忽略的文件，以及 `node_modules`、`target` 等依赖和构建目录，不会被索引。新建的索引目录包含自己的 `.gitignore`，因此这个本地缓存不会出现在 `git status` 中。如果索引目录原本已经存在，RemGraph 不会补写或修改该文件；此时请自行把索引目录加入项目的 `.gitignore`。

## 2. 检查索引

```sh
rem-graph status .
```

```text
OK (details: status -v | commands: --help)
```

`status` 默认输出精简结果以帮编码 Agent 节省 token。加上 `-v`（`--verbose`）可查看完整统计、节点/语言分布与待同步文件列表：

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

`status --json` 以脚本可读的形式给出同样的信息，包括索引是否最新，以及建立索引后有哪些文件发生了变化。

## 3. 查看一个符号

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

`node` 打印符号的源码，以及它调用了什么、被什么调用，方便继续沿着调用链查看。传入文件路径时，它会打印带行号的文件内容和依赖该文件的其他文件。输出是 Markdown 格式，因为同样的文本也会提供给编码 Agent。

## 4. 了解一块代码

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

输出接着列出四个文件的源码。`explore` 接受一个问题或几个名称，找出涉及的符号，按文件返回它们的源码、依赖它们的代码，以及它们之间的调用。它是 `rem_graph_explore` 在命令行中的对应命令，而 `rem_graph_explore` 是编码 Agent 调用最多的工具。

## 5. 跟踪调用和改动

`search` 按名称查找符号，最匹配的排在最前。`callers` 和 `callees` 沿调用关系前进一步；`impact` 沿调用方的调用方逐层展开，列出改动会影响的全部代码，并按文件分组：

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

这些命令都支持 `--json`，供脚本使用。

## 下一步

- [接入编码 Agent](agents.md)，让它自己提出这些问题。
- [打开浏览器查看器](viewer.md)，以可视化方式阅读同一份索引。
- [保持索引最新](keeping-current.md)，在编辑代码时跟上变化。
