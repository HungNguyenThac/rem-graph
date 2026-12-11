import assert from "node:assert/strict";
import test from "node:test";
import { localizePath } from "../../src/.vitepress/theme/components/home/data.ts";
import {
  USE_CASES_HUB_DATA,
  countUseCaseCategory,
  filterUseCaseCards,
} from "../../src/.vitepress/theme/components/home/pages/data/use-cases.ts";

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
  "/risk-and-dead-code",
  "/architecture-exploration",
  "/execution-flow-tracing",
  "/compare/grep-lsp",
  "/compare/vector-rag",
  "/compare/cloud-indexers",
  "/compare/scip",
  "/ai-platform",
  "/enterprise",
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

test("Use Cases Hub filters cards by category and keeps locale parity + valid localized hrefs", () => {
  const enCards = USE_CASES_HUB_DATA.en.directory.cards;
  assert.equal(countUseCaseCategory(enCards, "all"), enCards.length);
  assert.deepEqual(
    filterUseCaseCards(enCards, "all").map((c) => c.id),
    enCards.map((c) => c.id),
  );

  const multiWorktree = filterUseCaseCards(enCards, "multi-worktree");
  assert.ok(multiWorktree.length > 0);
  assert.equal(countUseCaseCategory(enCards, "multi-worktree"), multiWorktree.length);
  for (const card of multiWorktree) {
    assert.ok(card.categories.includes("multi-worktree"));
  }
  assert.ok(multiWorktree.some((c) => c.id === "agentic-ai"));
  assert.ok(multiWorktree.some((c) => c.id === "layer-lens"));
  assert.ok(!multiWorktree.some((c) => c.id === "graphrag"));

  const ciAudits = filterUseCaseCards(enCards, "ci-audits");
  assert.ok(ciAudits.length > 0);
  for (const card of ciAudits) {
    assert.ok(card.categories.includes("ci-audits"));
  }

  for (const locale of ["zh", "en", "vi"]) {
    const cards = USE_CASES_HUB_DATA[locale].directory.cards;
    assert.deepEqual(
      cards.map((c) => c.id),
      enCards.map((c) => c.id),
    );
    for (const card of cards) {
      const expected = locale === "zh" ? card.href : `/${locale}${card.href}`;
      assert.equal(localizePath(card.href, locale), expected);
    }
  }
});
