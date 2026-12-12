import assert from "node:assert/strict";
import test from "node:test";
import {
  DEFAULT_SITE_ORIGIN,
  buildSeoHeadTags,
  filterSitemapItems,
  relativePathToRouteUrl,
  resolveSiteOrigin,
  sanitizePageTitle,
} from "../../src/.vitepress/seo.ts";

test("resolveSiteOrigin normalizes valid HTTPS origins and rejects upstream/preview/credential hosts", () => {
  assert.equal(resolveSiteOrigin(undefined, true), DEFAULT_SITE_ORIGIN);
  assert.equal(resolveSiteOrigin("https://remgraph.dev///", true), "https://remgraph.dev");
  assert.equal(resolveSiteOrigin("https://RemGraph.DEV:443///", true), "https://remgraph.dev");
  assert.equal(resolveSiteOrigin("https://remgraph.dev:8443", true), "https://remgraph.dev:8443");

  assert.throws(() => resolveSiteOrigin("http://remgraph.dev", true), /protocol must be https/);
  assert.throws(
    () => resolveSiteOrigin("https://user:pass@remgraph.dev", true),
    /must not include credentials/,
  );
  assert.throws(
    () => resolveSiteOrigin("https://remgraph.dev/docs", true),
    /must not include path/,
  );
  assert.throws(() => resolveSiteOrigin("https://firlab.app", false), /upstream host/);
  assert.throws(() => resolveSiteOrigin("https://docs.firlab.app", true), /upstream host/);
  assert.throws(
    () => resolveSiteOrigin("https://preview.remgraph.dev", true),
    /preview\/local host/,
  );
  assert.throws(() => resolveSiteOrigin("https://localhost:4173", true), /preview\/local host/);
  assert.throws(() => resolveSiteOrigin("https://[::1]:4173", true), /preview\/local host/);
  assert.throws(() => resolveSiteOrigin("https://0.0.0.0", true), /preview\/local host/);
  // Preview mode allows preview hostname (still rejects upstream)
  assert.equal(
    resolveSiteOrigin("https://preview.remgraph.example", false),
    "https://preview.remgraph.example",
  );
});

test("relativePathToRouteUrl and sanitizePageTitle normalize VitePress paths and headings", () => {
  assert.equal(relativePathToRouteUrl("index.md"), "/");
  assert.equal(relativePathToRouteUrl("en/index.md"), "/en/");
  assert.equal(relativePathToRouteUrl("vi/docs/index.md"), "/vi/docs/");
  assert.equal(relativePathToRouteUrl("docs/guide/install.md"), "/docs/guide/install");
  assert.equal(relativePathToRouteUrl("en/docs/reference/cli.md"), "/en/docs/reference/cli");

  assert.equal(sanitizePageTitle('浏览器查看器 <StatusTag status="preview" />'), "浏览器查看器");
});

test("buildSeoHeadTags emits canonical, reciprocal hreflang with x-default, and localized OG for translated pages", () => {
  const tags = buildSeoHeadTags({
    routeUrl: "/vi/docs/guide/install",
    routeMeta: {
      locale: "vi",
      lang: "vi",
      ogLocale: "vi_VN",
      pointer: false,
      alternates: {
        "zh-CN": "/docs/guide/install",
        en: "/en/docs/guide/install",
        vi: "/vi/docs/guide/install",
      },
      xDefault: "/en/docs/guide/install",
    },
    siteOrigin: "https://remgraph.dev",
    title: "Cài đặt | RemGraph",
    description: "Hướng dẫn cài đặt RemGraph cục bộ.",
    isProduction: true,
  });

  const findLink = (rel, hreflang) =>
    tags.find(
      ([tag, attrs]) =>
        tag === "link" &&
        attrs.rel === rel &&
        (hreflang === undefined || attrs.hreflang === hreflang),
    )?.[1];
  const findMeta = (key, value) =>
    tags.find(([tag, attrs]) => tag === "meta" && attrs[key] === value)?.[1];

  assert.equal(findLink("canonical")?.href, "https://remgraph.dev/vi/docs/guide/install");
  assert.equal(findLink("alternate", "zh-CN")?.href, "https://remgraph.dev/docs/guide/install");
  assert.equal(findLink("alternate", "en")?.href, "https://remgraph.dev/en/docs/guide/install");
  assert.equal(findLink("alternate", "vi")?.href, "https://remgraph.dev/vi/docs/guide/install");
  assert.equal(
    findLink("alternate", "x-default")?.href,
    "https://remgraph.dev/en/docs/guide/install",
  );
  assert.equal(findMeta("name", "robots"), undefined);
  assert.equal(findMeta("property", "og:locale")?.content, "vi_VN");
  const ogAltLocales = tags
    .filter(([tag, attrs]) => tag === "meta" && attrs.property === "og:locale:alternate")
    .map(([, attrs]) => attrs.content);
  assert.deepEqual(ogAltLocales, ["zh_CN", "en_US"]);
  assert.equal(
    findMeta("property", "og:image")?.content,
    "https://remgraph.dev/og/rem-graph-vi.png",
  );
  assert.equal(findMeta("property", "og:image:width")?.content, "1200");
  assert.equal(findMeta("property", "og:image:height")?.content, "630");
  assert.equal(findMeta("property", "og:type")?.content, "article");
  assert.equal(findMeta("name", "twitter:card")?.content, "summary_large_image");
});

test("buildSeoHeadTags marks pointer pages noindex in production and omits hreflang on pointers and EN-only refs", () => {
  const pointerTags = buildSeoHeadTags({
    routeUrl: "/docs/reference/cli",
    routeMeta: {
      locale: "zh",
      lang: "zh-CN",
      ogLocale: "zh_CN",
      pointer: true,
      alternates: {},
      xDefault: null,
    },
    siteOrigin: "https://remgraph.dev",
    title: "CLI 参考 | RemGraph",
    description: "CLI 参考导引",
    isProduction: true,
  });

  assert.ok(
    pointerTags.some(
      ([tag, attrs]) =>
        tag === "meta" && attrs.name === "robots" && attrs.content === "noindex, follow",
    ),
  );
  assert.equal(
    pointerTags.filter(([tag, attrs]) => tag === "link" && attrs.rel === "alternate").length,
    0,
  );
  assert.equal(
    pointerTags.filter(([tag, attrs]) => tag === "meta" && attrs.property === "og:locale:alternate")
      .length,
    0,
  );

  // In preview mode, global <meta name="robots" content="noindex"> is already emitted in config.head,
  // so buildSeoHeadTags must not emit a duplicate robots tag on pointer routes.
  const previewPointerTags = buildSeoHeadTags({
    routeUrl: "/docs/reference/cli",
    routeMeta: {
      locale: "zh",
      lang: "zh-CN",
      ogLocale: "zh_CN",
      pointer: true,
      alternates: {},
      xDefault: null,
    },
    siteOrigin: "https://preview.remgraph.example",
    title: "CLI 参考 | RemGraph",
    description: "CLI 参考导引",
    isProduction: false,
  });
  assert.equal(
    previewPointerTags.find(([tag, attrs]) => tag === "meta" && attrs.name === "robots"),
    undefined,
  );

  const enRefTags = buildSeoHeadTags({
    routeUrl: "/en/docs/reference/cli",
    routeMeta: {
      locale: "en",
      lang: "en",
      ogLocale: "en_US",
      pointer: false,
      alternates: {},
      xDefault: null,
    },
    siteOrigin: "https://remgraph.dev",
    title: "CLI Subcommand Reference | RemGraph",
    description: "CLI command inventory.",
    isProduction: true,
  });
  assert.equal(
    enRefTags.find(([tag, attrs]) => tag === "meta" && attrs.name === "robots"),
    undefined,
  );
  assert.equal(
    enRefTags.filter(([tag, attrs]) => tag === "link" && attrs.rel === "alternate").length,
    0,
  );
});

test("filterSitemapItems drops pointer pages, strips pointer alternates from EN-only refs, and adds x-default", () => {
  const manifest = {
    xDefaultDecision: "en",
    routes: {
      "/": {
        locale: "zh",
        lang: "zh-CN",
        ogLocale: "zh_CN",
        pointer: false,
        alternates: { "zh-CN": "/", en: "/en/", vi: "/vi/" },
        xDefault: "/en/",
      },
      "/en/": {
        locale: "en",
        lang: "en",
        ogLocale: "en_US",
        pointer: false,
        alternates: { "zh-CN": "/", en: "/en/", vi: "/vi/" },
        xDefault: "/en/",
      },
      "/vi/": {
        locale: "vi",
        lang: "vi",
        ogLocale: "vi_VN",
        pointer: false,
        alternates: { "zh-CN": "/", en: "/en/", vi: "/vi/" },
        xDefault: "/en/",
      },
      "/en/docs/reference/cli": {
        locale: "en",
        lang: "en",
        ogLocale: "en_US",
        pointer: false,
        alternates: {},
        xDefault: null,
      },
      "/docs/reference/cli": {
        locale: "zh",
        lang: "zh-CN",
        ogLocale: "zh_CN",
        pointer: true,
        alternates: {},
        xDefault: null,
      },
      "/vi/docs/reference/cli": {
        locale: "vi",
        lang: "vi",
        ogLocale: "vi_VN",
        pointer: true,
        alternates: {},
        xDefault: null,
      },
    },
  };

  const rawItems = [
    {
      url: "docs/reference/cli",
      links: [
        { lang: "zh-CN", url: "docs/reference/cli" },
        { lang: "en", url: "en/docs/reference/cli" },
        { lang: "vi", url: "vi/docs/reference/cli" },
      ],
    },
    {
      url: "en/docs/reference/cli",
      links: [
        { lang: "zh-CN", url: "docs/reference/cli" },
        { lang: "en", url: "en/docs/reference/cli" },
        { lang: "vi", url: "vi/docs/reference/cli" },
      ],
    },
    { url: "vi/docs/reference/cli" },
    { url: "en/" },
    { url: "" },
    { url: "vi/" },
  ];

  const filtered = filterSitemapItems(rawItems, manifest);
  assert.deepEqual(
    filtered.map((item) => item.url),
    ["", "en/", "en/docs/reference/cli", "vi/"],
  );
  assert.deepEqual(filtered[0].links, [
    { lang: "zh-CN", url: "" },
    { lang: "en", url: "en/" },
    { lang: "vi", url: "vi/" },
    { lang: "x-default", url: "en/" },
  ]);
  assert.equal(filtered[2].links, undefined);
});
