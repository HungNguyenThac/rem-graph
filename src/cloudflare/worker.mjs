/**
 * Cloudflare Pages Advanced Mode Worker (`_worker.js`) for the RemGraph website.
 *
 * Bundled verbatim inside each immutable preview/production archive so promotion
 * and rollback never rebuild or drift from repo state.
 *
 * Runtime environment variables (Cloudflare Pages Dashboard -> Settings -> Environment variables):
 * - MAINTENANCE_MODE: set to "1" or "true" to immediately return HTTP 503 across
 *   all routes (Launch #1 emergency take-down without touching production DNS).
 * - MAINTENANCE_RETRY_AFTER: optional integer seconds for Retry-After (default "300").
 * - RELEASE_CACHE_TTL: optional integer seconds (60..86400) for Edge caching of
 *   `/api/latest-release.json` (default "3600").
 */

const LATEST_RELEASE_PATH = "/api/latest-release.json";
const GITHUB_RELEASES_BASE = "https://github.com/HungNguyenThac/rem-graph/releases";
const GITHUB_LATEST_RELEASE_URL = `${GITHUB_RELEASES_BASE}/latest`;
const DEFAULT_RELEASE_TTL_SECONDS = 3600;
const RELEASE_TAG_RE = /\/releases\/tag\/(v\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/;

const MAINTENANCE_HTML = `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <meta name="robots" content="noindex, nofollow" />
  <title>RemGraph — Temporary Maintenance</title>
  <style>
    :root { color-scheme: light dark; }
    body { font-family: system-ui, -apple-system, sans-serif; margin: 0; padding: 2.5rem 1.25rem; line-height: 1.6; }
    main { max-width: 40rem; margin: 0 auto; }
    h1 { font-size: 1.5rem; margin-bottom: 0.75rem; }
    p { margin: 0.5rem 0; }
    code { font-family: ui-monospace, SFMono-Regular, monospace; }
  </style>
</head>
<body>
  <main>
    <h1>RemGraph — Temporary Maintenance (HTTP 503)</h1>
    <p><strong>EN:</strong> The RemGraph website is undergoing brief maintenance. Please retry shortly, or visit the repository at <a href="https://github.com/HungNguyenThac/rem-graph">github.com/HungNguyenThac/rem-graph</a>.</p>
    <p><strong>ZH:</strong> RemGraph 官网正在进行短暂维护，请稍后重试，或访问代码仓库 <a href="https://github.com/HungNguyenThac/rem-graph">github.com/HungNguyenThac/rem-graph</a>。</p>
    <p><strong>VI:</strong> Website RemGraph đang bảo trì ngắn. Vui lòng thử lại sau ít phút hoặc xem mã nguồn tại <a href="https://github.com/HungNguyenThac/rem-graph">github.com/HungNguyenThac/rem-graph</a>.</p>
  </main>
</body>
</html>
`;

function isMaintenanceEnabled(env) {
  const raw = String(env?.MAINTENANCE_MODE ?? "")
    .trim()
    .toLowerCase();
  return raw === "1" || raw === "true" || raw === "yes";
}

function resolveRetryAfter(env) {
  const raw = String(env?.MAINTENANCE_RETRY_AFTER ?? "").trim();
  return /^\d+$/.test(raw) ? raw : "300";
}

function resolveReleaseTtl(env) {
  const raw = String(env?.RELEASE_CACHE_TTL ?? "").trim();
  if (!/^\d+$/.test(raw)) return DEFAULT_RELEASE_TTL_SECONDS;
  const parsed = Number.parseInt(raw, 10);
  return Math.min(86400, Math.max(60, parsed));
}

export function extractReleaseTag(location) {
  if (typeof location !== "string") return null;
  const match = location.trim().match(RELEASE_TAG_RE);
  return match ? match[1] : null;
}

async function handleLatestRelease(request, env, ctx, { fetchImpl, cache }) {
  if (request.method !== "GET" && request.method !== "HEAD") {
    return new Response("Method Not Allowed", {
      status: 405,
      headers: {
        Allow: "GET, HEAD",
        "Cache-Control": "no-store",
        "X-Robots-Tag": "noindex, nofollow",
      },
    });
  }

  const edgeCache = cache ?? globalThis.caches?.default ?? null;
  const cacheKey = new Request(new URL(LATEST_RELEASE_PATH, request.url).toString(), {
    method: "GET",
  });

  if (edgeCache) {
    const cached = await edgeCache.match(cacheKey);
    if (cached) {
      return request.method === "HEAD"
        ? new Response(null, { status: cached.status, headers: cached.headers })
        : cached;
    }
  }

  let tag = null;
  try {
    const upstream = await fetchImpl(GITHUB_LATEST_RELEASE_URL, {
      method: "HEAD",
      redirect: "manual",
      headers: { "User-Agent": "rem-graph-site-worker" },
    });
    tag = extractReleaseTag(upstream.headers.get("location"));
  } catch {
    tag = null;
  }

  if (!tag) {
    return new Response(JSON.stringify({ error: "release_unavailable" }), {
      status: 502,
      headers: {
        "Content-Type": "application/json; charset=utf-8",
        "Cache-Control": "no-store",
        "X-Content-Type-Options": "nosniff",
        "Referrer-Policy": "strict-origin-when-cross-origin",
        "X-Robots-Tag": "noindex, nofollow",
      },
    });
  }

  const ttl = resolveReleaseTtl(env);
  const body = JSON.stringify({
    version: tag,
    url: `${GITHUB_RELEASES_BASE}/tag/${tag}`,
  });
  const headers = {
    "Content-Type": "application/json; charset=utf-8",
    "Cache-Control": `public, max-age=${ttl}, s-maxage=${ttl}, stale-while-revalidate=86400`,
    "X-Content-Type-Options": "nosniff",
    "Referrer-Policy": "strict-origin-when-cross-origin",
    "X-Robots-Tag": "noindex, nofollow",
  };
  const response = new Response(body, { status: 200, headers });

  if (edgeCache) {
    const putPromise = edgeCache.put(cacheKey, response.clone());
    if (ctx && typeof ctx.waitUntil === "function") {
      ctx.waitUntil(putPromise);
    } else {
      await putPromise;
    }
  }

  return request.method === "HEAD" ? new Response(null, { status: 200, headers }) : response;
}

export function createWorker({ siteTarget = "preview", fetchImpl = globalThis.fetch, cache } = {}) {
  const isPreview = siteTarget !== "production";

  return {
    async fetch(request, env, ctx) {
      if (isMaintenanceEnabled(env)) {
        return new Response(MAINTENANCE_HTML, {
          status: 503,
          statusText: "Service Unavailable",
          headers: {
            "Content-Type": "text/html; charset=utf-8",
            "Cache-Control": "no-store, max-age=0",
            "Retry-After": resolveRetryAfter(env),
            "X-Robots-Tag": "noindex, nofollow",
          },
        });
      }

      const pathname = new URL(request.url).pathname;
      if (pathname === LATEST_RELEASE_PATH) {
        return handleLatestRelease(request, env, ctx, { fetchImpl, cache });
      }

      const upstream = await env.ASSETS.fetch(request);
      const headers = new Headers(upstream.headers);
      headers.set("X-Content-Type-Options", "nosniff");
      headers.set("Referrer-Policy", "strict-origin-when-cross-origin");

      if (pathname.startsWith("/assets/")) {
        headers.set("Cache-Control", "public, max-age=31536000, immutable");
      }
      if (isPreview) {
        headers.set("X-Robots-Tag", "noindex, nofollow");
      }

      return new Response(upstream.body, {
        status: upstream.status,
        statusText: upstream.statusText,
        headers,
      });
    },
  };
}

export default createWorker({ siteTarget: "__SITE_TARGET__" });
