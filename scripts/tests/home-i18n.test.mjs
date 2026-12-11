import assert from "node:assert/strict";
import test from "node:test";
import { localizePath } from "../../src/.vitepress/theme/components/home/data.ts";

const MARKETING_SLUGS = [
  "/download",
  "/engine",
  "/layer-lens",
  "/viewer",
  "/tools",
  "/search",
  "/graphrag",
  "/ai-memory",
  "/agentic-ai",
  "/knowledge-graph",
  "/use-cases",
];

test("localizePath prefixes marketing routes and /docs/* for en and vi while preserving zh", () => {
  for (const slug of MARKETING_SLUGS) {
    assert.equal(localizePath(slug, "zh"), slug);
    assert.equal(localizePath(slug, "en"), `/en${slug}`);
    assert.equal(localizePath(slug, "vi"), `/vi${slug}`);
    assert.equal(localizePath(`${slug}#install`, "en"), `/en${slug}#install`);
    assert.equal(localizePath(`${slug}?tab=unix`, "vi"), `/vi${slug}?tab=unix`);
  }

  assert.equal(localizePath("/docs/guide/quick-start", "zh"), "/docs/guide/quick-start");
  assert.equal(localizePath("/docs/guide/quick-start", "en"), "/en/docs/guide/quick-start");
  assert.equal(localizePath("/docs/guide/quick-start", "vi"), "/vi/docs/guide/quick-start");
});

test("localizePath leaves external URLs, already-prefixed EN refs, and anchors untouched", () => {
  assert.equal(localizePath("https://github.com/HungNguyenThac/rem-graph", "en"), "https://github.com/HungNguyenThac/rem-graph");
  assert.equal(localizePath("/en/docs/reference/cli", "vi"), "/en/docs/reference/cli");
  assert.equal(localizePath("#top", "en"), "#top");
});
