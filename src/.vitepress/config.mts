import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitepress";
import type { DefaultTheme, HeadConfig } from "vitepress";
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

function compareSemverTag(a: string, b: string): number {
  const parse = (tag: string) =>
    tag
      .replace(/^v/, "")
      .split(".")
      .map((n) => Number.parseInt(n, 10) || 0);
  const pa = parse(a);
  const pb = parse(b);
  for (let i = 0; i < 3; i += 1) {
    if (pa[i] !== pb[i]) return pa[i] - pb[i];
  }
  return 0;
}

function highestSemverTag(lines: string[]): string | null {
  const tags = lines
    .map((line) => line.trim().replace(/^.*refs\/tags\//, ""))
    .filter((tag) => /^v\d+\.\d+\.\d+$/.test(tag))
    .sort(compareSemverTag);
  return tags.length > 0 ? tags[tags.length - 1] : null;
}

function loadReleaseVersion(): string {
  const fromEnv = process.env.REM_GRAPH_RELEASE_VERSION?.trim();
  if (fromEnv) {
    return fromEnv.startsWith("v") ? fromEnv : `v${fromEnv}`;
  }
  try {
    const out = execFileSync("git", ["ls-remote", "--tags", "--refs", "origin", "v*"], {
      encoding: "utf-8",
      timeout: 3000,
      stdio: ["ignore", "pipe", "ignore"],
    });
    const remoteTag = highestSemverTag(out.split(/\r?\n/));
    if (remoteTag) return remoteTag;
  } catch {
    // Offline or no remote configured; fall back to local tags / Cargo.toml.
  }
  try {
    const out = execFileSync("git", ["tag", "--list", "v*"], {
      encoding: "utf-8",
      timeout: 1500,
      stdio: ["ignore", "pipe", "ignore"],
    });
    const localTag = highestSemverTag(out.split(/\r?\n/));
    if (localTag) return localTag;
  } catch {
    // Fall back to Cargo.toml.
  }
  const candidates = [
    path.resolve(process.cwd(), "Cargo.toml"),
    path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../Cargo.toml"),
  ];
  for (const candidate of candidates) {
    if (!existsSync(candidate)) continue;
    const raw = readFileSync(candidate, "utf-8");
    const match = raw.match(/\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"/m);
    if (match?.[1]) {
      return `v${match[1]}`;
    }
  }
  return "latest";
}

const isProduction = process.env.SITE_TARGET === "production";
const siteOrigin = resolveSiteOrigin(process.env.SITE_ORIGIN, isProduction);
const cfWebAnalyticsToken = process.env.CF_WEB_ANALYTICS_TOKEN?.trim() ?? "";
const routeSeoManifest = loadRouteSeoManifest();
const releaseVersion = loadReleaseVersion();

const productionAnalyticsHead: HeadConfig[] =
  isProduction && cfWebAnalyticsToken
    ? [
        [
          "script",
          {
            type: "module",
            src: "https://static.cloudflareinsights.com/beacon.min.js",
            "data-cf-beacon": JSON.stringify({ token: cfWebAnalyticsToken }),
          },
        ],
      ]
    : [];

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
    hooks: string;
    terms: string;
    flows: string;
    layerLens: string;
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
    link: `/docs/reference/${slug}`,
  });
  const enDev = (slug: string, name: string) => ({
    text: labels.enTag ? `${name} (${labels.enTag})` : name,
    link: `/docs/dev/${slug}`,
  });

  return [
    {
      text: labels.overview,
      items: [{ text: labels.docsHome, link: `${prefix}/docs/` }],
    },
    {
      text: labels.guide,
      collapsed: false,
      items: [
        { text: labels.whatIs, link: `${prefix}/docs/guide/what-is-rem-graph` },
        { text: labels.install, link: `${prefix}/docs/guide/install` },
        { text: labels.quickStart, link: `${prefix}/docs/guide/quick-start` },
        { text: labels.agents, link: `${prefix}/docs/guide/agents` },
        { text: labels.hooks, link: `${prefix}/docs/guide/hooks` },
        { text: labels.terms, link: `${prefix}/docs/guide/terms` },
        { text: labels.flows, link: `${prefix}/docs/guide/flows` },
        { text: labels.layerLens, link: `${prefix}/docs/guide/layer-lens` },
        { text: labels.configuration, link: `${prefix}/docs/guide/configuration` },
        { text: labels.viewer, link: `${prefix}/docs/guide/viewer` },
        { text: labels.keepingCurrent, link: `${prefix}/docs/guide/keeping-current` },
      ],
    },
    {
      text: labels.more,
      collapsed: false,
      items: [
        { text: labels.faq, link: `${prefix}/docs/reference/faq` },
        { text: labels.community, link: `${prefix}/docs/reference/community` },
        { text: labels.privacy, link: `${prefix}/docs/privacy` },
        { text: labels.developers, link: `${prefix}/docs/developers` },
      ],
    },
    {
      text: labels.reference,
      collapsed: false,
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
      collapsed: true,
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
    define: {
      __REM_GRAPH_VERSION__: JSON.stringify(releaseVersion),
    },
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
        ...productionAnalyticsHead,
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
    search: {
      provider: "local",
      options: {
        locales: {
          zh: {
            translations: {
              button: { buttonText: "搜索文档", buttonAriaLabel: "搜索文档" },
              modal: {
                noResultsText: "未找到相关内容",
                resetButtonTitle: "清除查询条件",
                footer: { selectText: "选择", navigateText: "切换", closeText: "关闭" },
              },
            },
          },
          vi: {
            translations: {
              button: { buttonText: "Tìm tài liệu", buttonAriaLabel: "Tìm tài liệu" },
              modal: {
                noResultsText: "Không tìm thấy kết quả cho",
                resetButtonTitle: "Xóa từ khóa tìm kiếm",
                footer: { selectText: "Chọn", navigateText: "Di chuyển", closeText: "Đóng" },
              },
            },
          },
        },
      },
    },
  },
  locales: {
    root: {
      label: "English",
      lang: "en",
      description: LOCALE_SEO.en.description,
      link: "/",
      themeConfig: {
        nav: [
          {
            text: "Product",
            items: [
              { text: "Home", link: "/" },
              { text: "Graph Engine", link: "/engine" },
              { text: "Layer-Lens", link: "/layer-lens" },
              { text: "Terms Gate & Search", link: "/search" },
              { text: "Business Flows", link: "/docs/guide/flows" },
              { text: "CLI & MCP Tools", link: "/tools" },
              { text: "Agent Guard Hooks", link: "/hooks" },
              { text: "Browser Viewer", link: "/viewer" },
              { text: "Use Cases", link: "/use-cases" },
              { text: "Download", link: "/download" },
              { text: "Support", link: "/support" },
            ],
          },
          { text: "Documentation", link: "/docs/" },
          { text: "Install", link: "/docs/guide/install" },
          { text: "CLI", link: "/docs/reference/cli" },
          { text: "MCP", link: "/docs/reference/mcp" },
        ],
        sidebar: {
          "/docs/": makeSidebar("", {
            overview: "Start",
            docsHome: "Documentation",
            guide: "Guide",
            whatIs: "What is RemGraph",
            install: "Install",
            quickStart: "Quick start",
            agents: "Coding agents",
            hooks: "Agent guard hooks",
            terms: "Project terms",
            flows: "Business flows",
            layerLens: "Layer-Lens (Worktrees)",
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
        footer: {
          message:
            'Local-first deterministic code graph for CLI and MCP · <a href="/docs/privacy">Data &amp; Privacy</a> · <a href="/support">Support</a>',
          copyright: "Released under the MIT License · RemGraph",
        },
        docFooter: { prev: "Previous page", next: "Next page" },
        langMenuLabel: "Language",
        sidebarMenuLabel: "Menu",
        returnToTopLabel: "Return to top",
        darkModeSwitchLabel: "Appearance",
        outline: { level: [2, 3], label: "On this page" },
      },
    },
    zh: {
      label: "简体中文",
      lang: "zh-CN",
      description: LOCALE_SEO.zh.description,
      link: "/zh/",
      themeConfig: {
        nav: [
          {
            text: "产品",
            items: [
              { text: "首页", link: "/zh/" },
              { text: "代码图引擎", link: "/zh/engine" },
              { text: "Layer-Lens 多分支隔离", link: "/zh/layer-lens" },
              { text: "Terms 网关与搜索", link: "/zh/search" },
              { text: "业务流程（Flows）", link: "/zh/docs/guide/flows" },
              { text: "CLI 与 MCP 工具", link: "/zh/tools" },
              { text: "Agent 守护钩子", link: "/zh/hooks" },
              { text: "浏览器查看器", link: "/zh/viewer" },
              { text: "使用场景", link: "/zh/use-cases" },
              { text: "下载安装", link: "/zh/download" },
              { text: "支持", link: "/zh/support" },
            ],
          },
          { text: "文档", link: "/zh/docs/" },
          { text: "安装", link: "/zh/docs/guide/install" },
          { text: "CLI (English)", link: "/docs/reference/cli" },
          { text: "MCP (English)", link: "/docs/reference/mcp" },
        ],
        sidebar: {
          "/zh/docs/": makeSidebar("/zh", {
            overview: "开始",
            docsHome: "文档目录",
            guide: "使用指南",
            whatIs: "什么是 RemGraph",
            install: "安装",
            quickStart: "快速上手",
            agents: "接入编码助手",
            hooks: "Agent 守护钩子（Hooks）",
            terms: "项目术语表（Terms）",
            flows: "业务流程（Flows）",
            layerLens: "Layer-Lens（多分支工作树）",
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
        footer: {
          message:
            '本机确定性代码图谱，支持 CLI 与 MCP · <a href="/zh/docs/privacy">数据与隐私</a> · <a href="/zh/support">支持</a>',
          copyright: "基于 MIT 许可证开源 · RemGraph",
        },
        docFooter: { prev: "上一页", next: "下一页" },
        langMenuLabel: "语言",
        sidebarMenuLabel: "菜单",
        returnToTopLabel: "返回顶部",
        darkModeSwitchLabel: "主题",
        outline: { level: [2, 3], label: "本页目录" },
      },
    },
    vi: {
      label: "Tiếng Việt",
      lang: "vi",
      description: LOCALE_SEO.vi.description,
      link: "/vi/",
      themeConfig: {
        nav: [
          {
            text: "Sản phẩm",
            items: [
              { text: "Trang chủ", link: "/vi/" },
              { text: "Graph Engine", link: "/vi/engine" },
              { text: "Layer-Lens", link: "/vi/layer-lens" },
              { text: "Terms Gate & Tìm kiếm", link: "/vi/search" },
              { text: "Business Flows", link: "/vi/docs/guide/flows" },
              { text: "CLI & MCP Tools", link: "/vi/tools" },
              { text: "Agent Guard Hooks", link: "/vi/hooks" },
              { text: "Trình xem trình duyệt", link: "/vi/viewer" },
              { text: "Tình huống sử dụng", link: "/vi/use-cases" },
              { text: "Tải xuống", link: "/vi/download" },
              { text: "Hỗ trợ", link: "/vi/support" },
            ],
          },
          { text: "Tài liệu", link: "/vi/docs/" },
          { text: "Cài đặt", link: "/vi/docs/guide/install" },
          { text: "CLI (English)", link: "/docs/reference/cli" },
          { text: "MCP (English)", link: "/docs/reference/mcp" },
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
            hooks: "Guard Hooks cho Agent",
            terms: "Từ điển thuật ngữ (Terms)",
            flows: "Luồng nghiệp vụ (Flows)",
            layerLens: "Layer-Lens (Đa worktree)",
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
        footer: {
          message:
            'Đồ thị mã nguồn xác định trên máy cho CLI và MCP · <a href="/vi/docs/privacy">Dữ liệu &amp; Quyền riêng tư</a> · <a href="/vi/support">Hỗ trợ</a>',
          copyright: "Phát hành theo giấy phép MIT · RemGraph",
        },
        docFooter: { prev: "Trang trước", next: "Trang sau" },
        langMenuLabel: "Ngôn ngữ",
        sidebarMenuLabel: "Menu",
        returnToTopLabel: "Lên đầu trang",
        darkModeSwitchLabel: "Giao diện",
        outline: { level: [2, 3], label: "Trên trang này" },
      },
    },
  },
});
