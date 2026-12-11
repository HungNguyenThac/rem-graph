import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitepress";
import type { DefaultTheme } from "vitepress";
import {
  LOCALE_SEO,
  type RouteSeoManifest,
  buildSeoHeadTags,
  filterSitemapItems,
  isHomeRoute,
  relativePathToRouteUrl,
  resolveSiteOrigin,
  sanitizePageTitle,
} from "./seo";

function loadRouteSeoManifest(): RouteSeoManifest {
  const candidates = [
    path.resolve(process.cwd(), ".site-stage/.vitepress/site-routes.json"),
    path.resolve(path.dirname(fileURLToPath(import.meta.url)), "site-routes.json"),
  ];
  for (const candidate of candidates) {
    if (existsSync(candidate)) {
      return JSON.parse(readFileSync(candidate, "utf-8")) as RouteSeoManifest;
    }
  }
  throw new Error(
    `Missing staged route SEO manifest site-routes.json (checked: ${candidates.join(", ")}). Run python3 scripts/prepare-site.py first.`,
  );
}

const isProduction = process.env.SITE_TARGET === "production";
const siteOrigin = resolveSiteOrigin(process.env.SITE_ORIGIN, isProduction);
const routeSeoManifest = loadRouteSeoManifest();

function makeSidebar(
  prefix: string,
  labels: {
    overview: string;
    docsHome: string;
    guide: string;
    whatIs: string;
    install: string;
    quickStart: string;
    agents: string;
    configuration: string;
    viewer: string;
    keepingCurrent: string;
    more: string;
    faq: string;
    community: string;
    privacy: string;
    developers: string;
    reference: string;
    devReference: string;
    enTag: string;
  },
): DefaultTheme.SidebarItem[] {
  const enRef = (slug: string, name: string) => ({
    text: labels.enTag ? `${name} (${labels.enTag})` : name,
    link: `/en/docs/reference/${slug}`,
  });
  const enDev = (slug: string, name: string) => ({
    text: labels.enTag ? `${name} (${labels.enTag})` : name,
    link: `/en/docs/dev/${slug}`,
  });

  return [
    {
      text: labels.overview,
      items: [{ text: labels.docsHome, link: `${prefix}/docs/` }],
    },
    {
      text: labels.guide,
      items: [
        { text: labels.whatIs, link: `${prefix}/docs/guide/what-is-rem-graph` },
        { text: labels.install, link: `${prefix}/docs/guide/install` },
        { text: labels.quickStart, link: `${prefix}/docs/guide/quick-start` },
        { text: labels.agents, link: `${prefix}/docs/guide/agents` },
        { text: labels.configuration, link: `${prefix}/docs/guide/configuration` },
        { text: labels.viewer, link: `${prefix}/docs/guide/viewer` },
        { text: labels.keepingCurrent, link: `${prefix}/docs/guide/keeping-current` },
      ],
    },
    {
      text: labels.more,
      items: [
        { text: labels.faq, link: `${prefix}/docs/reference/faq` },
        { text: labels.community, link: `${prefix}/docs/reference/community` },
        { text: labels.privacy, link: `${prefix}/docs/privacy` },
        { text: labels.developers, link: `${prefix}/docs/developers` },
      ],
    },
    {
      text: labels.reference,
      items: [
        enRef("cli", "CLI"),
        enRef("mcp", "MCP"),
        enRef("ui", "Browser Viewer"),
        enRef("languages", "Languages"),
        enRef("godot", "Godot"),
        enRef("troubleshooting", "Troubleshooting"),
      ],
    },
    {
      text: labels.devReference,
      items: [
        enDev("architecture", "Architecture"),
        enDev("data-model", "Data Model"),
        enDev("equivalence", "Equivalence"),
        enDev("grammar-manifest", "Grammar Manifest"),
        enDev("embedded-extraction", "Embedded Extraction"),
        enDev("benchmark", "Benchmark"),
        enDev("benchmark-results", "Benchmark Results"),
        enDev("benchmark-comparison", "Benchmark Comparison"),
      ],
    },
  ];
}

function githubSlugify(heading: string): string {
  // Match GitHub / scripts/docs-check.py slug_base so every relative #anchor in
  // docs/*.md and docs/site/ resolves identically on GitHub and VitePress.
  const cleaned = heading
    .replace(/<[^>]+>/g, "")
    .replace(/`/g, "")
    .trim()
    .toLowerCase();
  let kept = "";
  for (const ch of cleaned) {
    if (ch === "-" || ch === "_" || ch === " " || /\s/.test(ch) || /[\p{L}\p{N}\p{M}]/u.test(ch)) {
      kept += ch;
    }
  }
  return kept.trim().replace(/\s/g, "-");
}

export default defineConfig({
  title: "RemGraph",
  cleanUrls: true,
  outDir: "../src/.vitepress/dist",
  cacheDir: "../src/.vitepress/cache",
  sitemap: isProduction
    ? {
        hostname: siteOrigin,
        transformItems: (items) => filterSitemapItems(items, routeSeoManifest),
      }
    : undefined,
  transformPageData(pageData) {
    const routeUrl = relativePathToRouteUrl(pageData.relativePath);
    const routeMeta = routeSeoManifest.routes[routeUrl];
    if (!routeMeta) {
      return;
    }
    const localeCfg = LOCALE_SEO[routeMeta.locale];
    if (isHomeRoute(routeUrl)) {
      pageData.title = localeCfg.homeTitle;
      pageData.titleTemplate = false;
    } else if (pageData.title) {
      pageData.title = sanitizePageTitle(pageData.title);
    }
    if (!pageData.description?.trim()) {
      pageData.description = localeCfg.description;
    }
    pageData.frontmatter.seoAlternates = routeMeta.alternates;
    if (pageData.frontmatter.pageClass === "rg-home-page") {
      pageData.frontmatter.navbar = false;
      pageData.frontmatter.footer = false;
    }
  },
  transformHead(ctx) {
    const routeUrl = relativePathToRouteUrl(ctx.pageData.relativePath);
    const routeMeta = routeSeoManifest.routes[routeUrl];
    if (!routeMeta) {
      return;
    }
    return buildSeoHeadTags({
      routeUrl,
      routeMeta,
      siteOrigin,
      title: ctx.title,
      description: ctx.description,
      isProduction,
    });
  },
  markdown: {
    anchor: {
      slugify: githubSlugify,
    },
  },
  vite: {
    css: {
      postcss: {
        plugins: [],
      },
    },
  },
  head: isProduction
    ? [
        ["meta", { name: "color-scheme", content: "light dark" }],
        ["link", { rel: "icon", type: "image/svg+xml", href: "/rem-graph-logo.svg" }],
        ["noscript", {}, '<link rel="stylesheet" href="/nojs-dark.css">'],
      ]
    : [
        ["meta", { name: "color-scheme", content: "light dark" }],
        ["link", { rel: "icon", type: "image/svg+xml", href: "/rem-graph-logo.svg" }],
        ["noscript", {}, '<link rel="stylesheet" href="/nojs-dark.css">'],
        ["meta", { name: "robots", content: "noindex" }],
      ],
  themeConfig: {
    logo: "/rem-graph-logo.svg",
    socialLinks: [{ icon: "github", link: "https://github.com/HungNguyenThac/rem-graph" }],
  },
  locales: {
    root: {
      label: "简体中文",
      lang: "zh-CN",
      description: LOCALE_SEO.zh.description,
      link: "/",
      themeConfig: {
        nav: [
          { text: "首页", link: "/" },
          { text: "文档", link: "/docs/" },
          { text: "安装", link: "/docs/guide/install" },
          { text: "CLI (English)", link: "/en/docs/reference/cli" },
          { text: "MCP (English)", link: "/en/docs/reference/mcp" },
        ],
        sidebar: {
          "/docs/": makeSidebar("", {
            overview: "开始",
            docsHome: "文档目录",
            guide: "使用指南",
            whatIs: "什么是 RemGraph",
            install: "安装",
            quickStart: "快速上手",
            agents: "接入编码助手",
            configuration: "配置",
            viewer: "浏览器查看器",
            keepingCurrent: "保持索引同步",
            more: "更多",
            faq: "常见问题",
            community: "社区",
            privacy: "隐私",
            developers: "开发者",
            reference: "参考文档（英文）",
            devReference: "架构与基准（英文）",
            enTag: "English",
          }),
        },
        langMenuLabel: "语言",
        sidebarMenuLabel: "菜单",
        returnToTopLabel: "返回顶部",
        darkModeSwitchLabel: "主题",
        outline: { level: [2, 3], label: "本页目录" },
      },
    },
    en: {
      label: "English",
      lang: "en",
      description: LOCALE_SEO.en.description,
      link: "/en/",
      themeConfig: {
        nav: [
          { text: "Home", link: "/en/" },
          { text: "Documentation", link: "/en/docs/" },
          { text: "Install", link: "/en/docs/guide/install" },
          { text: "CLI", link: "/en/docs/reference/cli" },
          { text: "MCP", link: "/en/docs/reference/mcp" },
        ],
        sidebar: {
          "/en/docs/": makeSidebar("/en", {
            overview: "Start",
            docsHome: "Documentation",
            guide: "Guide",
            whatIs: "What is RemGraph",
            install: "Install",
            quickStart: "Quick start",
            agents: "Coding agents",
            configuration: "Configuration",
            viewer: "Browser viewer",
            keepingCurrent: "Keeping current",
            more: "More",
            faq: "FAQ",
            community: "Community",
            privacy: "Privacy",
            developers: "Developers",
            reference: "Reference",
            devReference: "Architecture & benchmarks",
            enTag: "",
          }),
        },
        langMenuLabel: "Language",
        sidebarMenuLabel: "Menu",
        returnToTopLabel: "Return to top",
        darkModeSwitchLabel: "Appearance",
        outline: { level: [2, 3], label: "On this page" },
      },
    },
    vi: {
      label: "Tiếng Việt",
      lang: "vi",
      description: LOCALE_SEO.vi.description,
      link: "/vi/",
      themeConfig: {
        nav: [
          { text: "Trang chủ", link: "/vi/" },
          { text: "Tài liệu", link: "/vi/docs/" },
          { text: "Cài đặt", link: "/vi/docs/guide/install" },
          { text: "CLI (English)", link: "/en/docs/reference/cli" },
          { text: "MCP (English)", link: "/en/docs/reference/mcp" },
        ],
        sidebar: {
          "/vi/docs/": makeSidebar("/vi", {
            overview: "Bắt đầu",
            docsHome: "Mục lục tài liệu",
            guide: "Hướng dẫn",
            whatIs: "RemGraph là gì",
            install: "Cài đặt",
            quickStart: "Bắt đầu nhanh",
            agents: "Coding agents",
            configuration: "Cấu hình",
            viewer: "Trình xem trình duyệt",
            keepingCurrent: "Giữ index luôn mới",
            more: "Khác",
            faq: "Câu hỏi thường gặp",
            community: "Cộng đồng",
            privacy: "Quyền riêng tư",
            developers: "Nhà phát triển",
            reference: "Tham chiếu (English)",
            devReference: "Kiến trúc & benchmark (English)",
            enTag: "English",
          }),
        },
        langMenuLabel: "Ngôn ngữ",
        sidebarMenuLabel: "Menu",
        returnToTopLabel: "Lên đầu trang",
        darkModeSwitchLabel: "Giao diện",
        outline: { level: [2, 3], label: "Trên trang này" },
      },
    },
  },
});
