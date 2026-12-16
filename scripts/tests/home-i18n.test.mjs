import assert from "node:assert/strict";
import test from "node:test";
import { localizePath } from "../../src/.vitepress/theme/components/home/data.ts";
import {
  USE_CASES_HUB_DATA,
  countUseCaseCategory,
  filterUseCaseCards,
} from "../../src/.vitepress/theme/components/home/pages/data/use-cases.ts";
import {
  BLOG_HUB_DATA,
  countBlogCategory,
  filterBlogPosts,
} from "../../src/.vitepress/theme/components/home/pages/data/blog.ts";
import {
  CONTACT_PAGE_DATA,
  SECURITY_POLICY_URL,
  buildGitHubIssueHref,
  validateContactForm,
} from "../../src/.vitepress/theme/components/home/pages/data/contact-us.ts";
import { CUSTOMER_STORIES_DATA } from "../../src/.vitepress/theme/components/home/pages/data/customer-stories.ts";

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
  "/blog",
  "/contact-us",
  "/support",
  "/customer-stories",
  "/benchmarks",
];

test("localizePath prefixes marketing routes and /docs/* for zh and vi while preserving en", () => {
  for (const slug of MARKETING_SLUGS) {
    assert.equal(localizePath(slug, "en"), slug);
    assert.equal(localizePath(slug, "zh"), `/zh${slug}`);
    assert.equal(localizePath(slug, "vi"), `/vi${slug}`);
    assert.equal(localizePath(`${slug}#install`, "zh"), `/zh${slug}#install`);
    assert.equal(localizePath(`${slug}?tab=unix`, "vi"), `/vi${slug}?tab=unix`);
  }

  assert.equal(localizePath("/docs/guide/quick-start", "en"), "/docs/guide/quick-start");
  assert.equal(localizePath("/docs/guide/quick-start", "zh"), "/zh/docs/guide/quick-start");
  assert.equal(localizePath("/docs/guide/quick-start", "vi"), "/vi/docs/guide/quick-start");
});

test("localizePath leaves external URLs, EN-only refs, and anchors untouched", () => {
  assert.equal(
    localizePath("https://github.com/HungNguyenThac/rem-graph", "en"),
    "https://github.com/HungNguyenThac/rem-graph",
  );
  assert.equal(localizePath("/docs/reference/cli", "vi"), "/docs/reference/cli");
  assert.equal(localizePath("/docs/dev/architecture", "zh"), "/docs/dev/architecture");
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
      const expected = locale === "en" ? card.href : `/${locale}${card.href}`;
      assert.equal(localizePath(card.href, locale), expected);
    }
  }
});

test("Blog Hub filters posts by category and preserves locale parity", () => {
  const enPosts = BLOG_HUB_DATA.en.directory.posts;
  assert.equal(countBlogCategory(enPosts, "all"), enPosts.length);
  assert.equal(filterBlogPosts(enPosts, "all").length, enPosts.length);

  for (const cat of ["releases", "architecture", "benchmarks"]) {
    const filtered = filterBlogPosts(enPosts, cat);
    assert.ok(filtered.length > 0);
    assert.equal(countBlogCategory(enPosts, cat), filtered.length);
    for (const post of filtered) {
      assert.equal(post.category, cat);
    }
  }

  for (const locale of ["zh", "en", "vi"]) {
    const posts = BLOG_HUB_DATA[locale].directory.posts;
    assert.deepEqual(
      posts.map((p) => p.id),
      enPosts.map((p) => p.id),
    );
  }
});

test("Contact form validates required fields and builds a prefilled GitHub issue URL", () => {
  const msgs = CONTACT_PAGE_DATA.en.form.validation;

  const empty = validateContactForm(
    { name: "", email: "not-an-email", organization: "", topic: "", message: "short" },
    msgs,
  );
  assert.equal(empty.valid, false);
  assert.equal(empty.errors.name, msgs.nameRequired);
  assert.equal(empty.errors.email, msgs.emailInvalid);
  assert.equal(empty.errors.topic, msgs.topicRequired);
  assert.equal(empty.errors.message, msgs.messageTooShort);

  const whitespace = validateContactForm(
    { name: "   ", email: "   ", organization: "", topic: "   ", message: "         " },
    msgs,
  );
  assert.equal(whitespace.valid, false);
  assert.equal(whitespace.errors.name, msgs.nameRequired);
  assert.equal(whitespace.errors.email, msgs.emailInvalid);
  assert.equal(whitespace.errors.topic, msgs.topicRequired);
  assert.equal(whitespace.errors.message, msgs.messageTooShort);

  const validValues = {
    name: "Ada Lovelace",
    email: "ada@example.com",
    organization: "Platform Eng",
    topic: "enterprise-layer-lens",
    message: "We run 8 parallel agent worktrees on a 40k-file monorepo.",
  };
  const ok = validateContactForm(validValues, msgs);
  assert.equal(ok.valid, true);
  assert.deepEqual(ok.errors, {});

  const href = buildGitHubIssueHref(validValues);
  const url = new URL(href);
  assert.equal(url.origin, "https://github.com");
  assert.equal(url.pathname, "/HungNguyenThac/rem-graph/issues/new");
  assert.match(url.searchParams.get("title") ?? "", /enterprise-layer-lens/);
  const body = url.searchParams.get("body") ?? "";
  assert.match(body, /Ada Lovelace/);
  assert.ok(!href.includes("ada@example.com"), "public issue URL must not include email");
  assert.ok(body.includes("\n\nWe run 8 parallel agent worktrees"), "blank line before message");

  const securityHref = buildGitHubIssueHref({
    ...validValues,
    topic: "security-disclosure",
  });
  assert.equal(securityHref, SECURITY_POLICY_URL);
});

test("Customer Stories Hub filters stories by scenario and preserves locale parity", () => {
  const enStories = CUSTOMER_STORIES_DATA.en.directory.posts;
  assert.equal(countBlogCategory(enStories, "all"), enStories.length);

  for (const cat of ["monorepo", "ai-agents", "benchmarks"]) {
    const filtered = filterBlogPosts(enStories, cat);
    assert.ok(filtered.length > 0);
    assert.equal(countBlogCategory(enStories, cat), filtered.length);
    for (const story of filtered) {
      assert.equal(story.category, cat);
    }
  }

  for (const locale of ["zh", "en", "vi"]) {
    const stories = CUSTOMER_STORIES_DATA[locale].directory.posts;
    assert.deepEqual(
      stories.map((s) => s.id),
      enStories.map((s) => s.id),
    );
  }
});
