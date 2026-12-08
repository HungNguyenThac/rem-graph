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
 */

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

export function createWorker({ siteTarget = "preview" } = {}) {
  const isPreview = siteTarget !== "production";

  return {
    async fetch(request, env) {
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

      const upstream = await env.ASSETS.fetch(request);
      const headers = new Headers(upstream.headers);
      headers.set("X-Content-Type-Options", "nosniff");
      headers.set("Referrer-Policy", "strict-origin-when-cross-origin");

      const pathname = new URL(request.url).pathname;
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
