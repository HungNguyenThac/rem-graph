import type { HeadConfig } from "vitepress";

export type LocaleKey = "zh" | "en" | "vi";

export interface RouteSeoEntry {
  locale: LocaleKey;
  lang: string;
  ogLocale: string;
  pointer: boolean;
  alternates: Record<string, string>;
  xDefault: string | null;
}

export interface RouteSeoManifest {
  xDefaultDecision: string;
  routes: Record<string, RouteSeoEntry>;
}

export interface SitemapLinkLike {
  lang: string;
  url: string;
}

export interface SitemapItemLike {
  url: string;
  lastmod?: number | string | Date;
  links?: SitemapLinkLike[];
}

export const DEFAULT_SITE_ORIGIN = "https://remgraph.example";

const FORBIDDEN_UPSTREAM_HOSTS = ["firlab.app", "sunerpy.github.io"];

export const LOCALE_SEO: Record<
  LocaleKey,
  {
    lang: string;
    ogLocale: string;
    homeTitle: string;
    description: string;
    ogImage: string;
    ogImageAlt: string;
  }
> = {
  zh: {
    lang: "zh-CN",
    ogLocale: "zh_CN",
    homeTitle: "RemGraph — 本机确定性代码图谱与多工作树 Layer-Lens",
    description: "本机确定性代码图谱、项目术语表、业务流程与多工作树 Layer-Lens，支持 CLI 与 MCP。",
    ogImage: "/og/rem-graph-zh.png",
    ogImageAlt: "RemGraph：本机确定性代码图谱、Terms、Flows、多工作树 Layer-Lens 与 CLI/MCP 架构图",
  },
  en: {
    lang: "en",
    ogLocale: "en_US",
    homeTitle: "RemGraph — Local Code Graph & Branch-Isolated Layer-Lens",
    description:
      "Local-first deterministic code graph, project vocabulary, business flows, and branch-isolated Layer-Lens for CLI and MCP.",
    ogImage: "/og/rem-graph-en.png",
    ogImageAlt:
      "RemGraph: local-first deterministic code graph, Terms, Flows, branch-isolated Layer-Lens, and CLI/MCP diagram",
  },
  vi: {
    lang: "vi",
    ogLocale: "vi_VN",
    homeTitle: "RemGraph — Đồ thị mã nguồn cục bộ & Layer-Lens tách nhánh",
    description:
      "Đồ thị mã nguồn xác định trên máy, từ điển thuật ngữ, luồng nghiệp vụ và Layer-Lens tách nhánh cho CLI và MCP.",
    ogImage: "/og/rem-graph-vi.png",
    ogImageAlt:
      "RemGraph: đồ thị mã nguồn cục bộ, Terms, Flows, Layer-Lens tách nhánh và sơ đồ CLI/MCP",
  },
};

const LANG_TO_OG_LOCALE: Record<string, string> = {
  "zh-CN": "zh_CN",
  en: "en_US",
  vi: "vi_VN",
};

const HOME_ROUTES = new Set(["/", "/zh/", "/vi/"]);

export function resolveSiteOrigin(rawOrigin: string | undefined, isProduction: boolean): string {
  const candidate = (rawOrigin ?? "").trim() || DEFAULT_SITE_ORIGIN;
  const trimmed = candidate.replace(/\/+$/, "");

  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    throw new Error(`Invalid SITE_ORIGIN ${JSON.stringify(candidate)}: expected https://<host>`);
  }

  if (parsed.protocol !== "https:") {
    throw new Error(`Invalid SITE_ORIGIN ${JSON.stringify(candidate)}: protocol must be https:`);
  }
  if (parsed.username || parsed.password) {
    throw new Error(
      `Invalid SITE_ORIGIN ${JSON.stringify(candidate)}: origin must not include credentials`,
    );
  }
  if ((parsed.pathname && parsed.pathname !== "/") || parsed.search || parsed.hash) {
    throw new Error(
      `Invalid SITE_ORIGIN ${JSON.stringify(candidate)}: origin must not include path, query, or hash`,
    );
  }

  const host = parsed.hostname.toLowerCase();
  for (const banned of FORBIDDEN_UPSTREAM_HOSTS) {
    if (host === banned || host.endsWith(`.${banned}`)) {
      throw new Error(
        `Invalid SITE_ORIGIN ${JSON.stringify(candidate)}: upstream host ${banned} is forbidden`,
      );
    }
  }

  if (isProduction) {
    if (
      host === "localhost" ||
      host === "127.0.0.1" ||
      host === "[::1]" ||
      host === "::1" ||
      host === "0.0.0.0" ||
      host.endsWith(".local") ||
      host.startsWith("preview.") ||
      host.includes(".preview.") ||
      host.includes("-preview.")
    ) {
      throw new Error(
        `Invalid production SITE_ORIGIN ${JSON.stringify(candidate)}: preview/local host is forbidden`,
      );
    }
  }

  return parsed.origin;
}

export function relativePathToRouteUrl(relativePath: string): string {
  const normalized = relativePath.replace(/\\/g, "/").replace(/^\/+/, "");
  if (normalized === "index.md") {
    return "/";
  }
  if (normalized.endsWith("/index.md")) {
    return `/${normalized.slice(0, -"index.md".length)}`;
  }
  return `/${normalized.replace(/\.md$/, "")}`;
}

export function sitemapItemUrlToRouteUrl(itemUrl: string): string {
  const clean = itemUrl.replace(/^\/+/, "");
  if (!clean) {
    return "/";
  }
  return `/${clean}`;
}

export function routeUrlToSitemapUrl(routeUrl: string): string {
  if (routeUrl === "/") {
    return "";
  }
  return routeUrl.replace(/^\/+/, "");
}

export function sanitizePageTitle(rawTitle: string): string {
  return rawTitle
    .replace(/<[^>]+>/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

export function isHomeRoute(routeUrl: string): boolean {
  return HOME_ROUTES.has(routeUrl);
}

export function buildSeoHeadTags(params: {
  routeUrl: string;
  routeMeta: RouteSeoEntry;
  siteOrigin: string;
  title: string;
  description: string;
  isProduction: boolean;
}): HeadConfig[] {
  const { routeUrl, routeMeta, siteOrigin, isProduction } = params;
  const localeCfg = LOCALE_SEO[routeMeta.locale];
  const cleanTitle = sanitizePageTitle(params.title) || localeCfg.homeTitle;
  const cleanDescription = params.description.trim() || localeCfg.description;
  const canonicalUrl = `${siteOrigin}${routeUrl}`;
  const ogImageUrl = `${siteOrigin}${localeCfg.ogImage}`;

  const tags: HeadConfig[] = [["link", { rel: "canonical", href: canonicalUrl }]];

  // Preview sets <meta name="robots" content="noindex"> globally; in production,
  // keep stub EN-pointer pages out of search indexes while letting crawlers follow to EN.
  if (isProduction && routeMeta.pointer) {
    tags.push(["meta", { name: "robots", content: "noindex, follow" }]);
  }

  // Emit reciprocal hreflang tags strictly for translated (non-pointer) route clusters.
  const alternateEntries = Object.entries(routeMeta.alternates);
  if (!routeMeta.pointer && alternateEntries.length >= 2) {
    for (const [hreflang, altPath] of alternateEntries) {
      tags.push(["link", { rel: "alternate", hreflang, href: `${siteOrigin}${altPath}` }]);
    }
    if (routeMeta.xDefault) {
      tags.push([
        "link",
        { rel: "alternate", hreflang: "x-default", href: `${siteOrigin}${routeMeta.xDefault}` },
      ]);
    }
  }

  tags.push(
    ["meta", { property: "og:type", content: isHomeRoute(routeUrl) ? "website" : "article" }],
    ["meta", { property: "og:site_name", content: "RemGraph" }],
    ["meta", { property: "og:title", content: cleanTitle }],
    ["meta", { property: "og:description", content: cleanDescription }],
    ["meta", { property: "og:url", content: canonicalUrl }],
    ["meta", { property: "og:locale", content: localeCfg.ogLocale }],
  );

  if (!routeMeta.pointer && alternateEntries.length >= 2) {
    for (const [altLang] of alternateEntries) {
      const altOgLocale = LANG_TO_OG_LOCALE[altLang];
      if (altOgLocale && altOgLocale !== localeCfg.ogLocale) {
        tags.push(["meta", { property: "og:locale:alternate", content: altOgLocale }]);
      }
    }
  }

  tags.push(
    ["meta", { property: "og:image", content: ogImageUrl }],
    ["meta", { property: "og:image:width", content: "1200" }],
    ["meta", { property: "og:image:height", content: "630" }],
    ["meta", { property: "og:image:type", content: "image/png" }],
    ["meta", { property: "og:image:alt", content: localeCfg.ogImageAlt }],
    ["meta", { name: "twitter:card", content: "summary_large_image" }],
    ["meta", { name: "twitter:title", content: cleanTitle }],
    ["meta", { name: "twitter:description", content: cleanDescription }],
    ["meta", { name: "twitter:image", content: ogImageUrl }],
    ["meta", { name: "twitter:image:alt", content: localeCfg.ogImageAlt }],
  );

  return tags;
}

export function filterSitemapItems<T extends SitemapItemLike>(
  items: T[],
  manifest: RouteSeoManifest,
): T[] {
  const kept: T[] = [];

  for (const item of items) {
    const routeUrl = sitemapItemUrlToRouteUrl(item.url);
    const meta = manifest.routes[routeUrl];
    if (!meta || meta.pointer) {
      continue;
    }

    const next: T = { ...item };
    const alternateEntries = Object.entries(meta.alternates);
    if (alternateEntries.length >= 2) {
      const links: SitemapLinkLike[] = alternateEntries.map(([lang, altPath]) => ({
        lang,
        url: routeUrlToSitemapUrl(altPath),
      }));
      if (meta.xDefault) {
        links.push({
          lang: "x-default",
          url: routeUrlToSitemapUrl(meta.xDefault),
        });
      }
      next.links = links;
    } else {
      delete next.links;
    }

    kept.push(next);
  }

  kept.sort((a, b) => a.url.localeCompare(b.url));
  return kept;
}
