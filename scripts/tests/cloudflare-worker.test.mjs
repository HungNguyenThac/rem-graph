import assert from "node:assert/strict";
import test from "node:test";
import { createWorker } from "../../src/cloudflare/worker.mjs";

function makeAssetsEnv(extraEnv = {}) {
  const seen = [];
  return {
    seen,
    env: {
      ASSETS: {
        async fetch(request) {
          seen.push(request.url);
          return new Response("<html>ok</html>", {
            status: 200,
            headers: { "Content-Type": "text/html; charset=utf-8" },
          });
        },
      },
      ...extraEnv,
    },
  };
}

test("production worker serves ASSETS with security headers and no global X-Robots-Tag", async () => {
  const worker = createWorker({ siteTarget: "production" });
  const { env, seen } = makeAssetsEnv();

  const res = await worker.fetch(
    new Request("https://remgraph.example/en/docs/reference/cli"),
    env,
  );
  assert.equal(res.status, 200);
  assert.equal(seen.length, 1);
  assert.equal(res.headers.get("X-Content-Type-Options"), "nosniff");
  assert.equal(res.headers.get("Referrer-Policy"), "strict-origin-when-cross-origin");
  assert.equal(res.headers.get("X-Robots-Tag"), null);
  assert.equal(res.headers.get("Cache-Control"), null);
});

test("production worker marks /assets/* immutable", async () => {
  const worker = createWorker({ siteTarget: "production" });
  const { env } = makeAssetsEnv();

  const res = await worker.fetch(new Request("https://remgraph.example/assets/app.abc123.js"), env);
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("Cache-Control"), "public, max-age=31536000, immutable");
});

test("preview worker adds X-Robots-Tag: noindex, nofollow on every response", async () => {
  const worker = createWorker({ siteTarget: "preview" });
  const { env } = makeAssetsEnv();

  const res = await worker.fetch(new Request("https://preview.remgraph.pages.dev/en/"), env);
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("X-Robots-Tag"), "noindex, nofollow");
});

test("MAINTENANCE_MODE=1 returns HTTP 503 with no-store, Retry-After, and trilingual notice without calling ASSETS", async () => {
  const worker = createWorker({ siteTarget: "production" });
  const { env, seen } = makeAssetsEnv({
    MAINTENANCE_MODE: "1",
    MAINTENANCE_RETRY_AFTER: "600",
  });

  const res = await worker.fetch(
    new Request("https://remgraph.example/en/docs/guide/install"),
    env,
  );
  assert.equal(res.status, 503);
  assert.equal(seen.length, 0);
  assert.equal(res.headers.get("Cache-Control"), "no-store, max-age=0");
  assert.equal(res.headers.get("Retry-After"), "600");
  assert.equal(res.headers.get("X-Robots-Tag"), "noindex, nofollow");
  const body = await res.text();
  assert.match(body, /EN:/);
  assert.match(body, /ZH:/);
  assert.match(body, /VI:/);
});

test("MAINTENANCE_MODE falls back to Retry-After 300 when custom value is invalid", async () => {
  const worker = createWorker({ siteTarget: "production" });
  const { env } = makeAssetsEnv({
    MAINTENANCE_MODE: "true",
    MAINTENANCE_RETRY_AFTER: "not-a-number",
  });

  const res = await worker.fetch(new Request("https://remgraph.example/"), env);
  assert.equal(res.status, 503);
  assert.equal(res.headers.get("Retry-After"), "300");
});

function makeMemoryCache() {
  const store = new Map();
  return {
    async match(req) {
      const hit = store.get(req.url);
      return hit ? hit.clone() : undefined;
    },
    async put(req, res) {
      store.set(req.url, res.clone());
    },
  };
}

test("/api/latest-release.json resolves GitHub latest tag and caches on edge", async () => {
  let upstreamCalls = 0;
  const cache = makeMemoryCache();
  const worker = createWorker({
    siteTarget: "production",
    cache,
    async fetchImpl(url, init) {
      upstreamCalls += 1;
      assert.equal(url, "https://github.com/HungNguyenThac/rem-graph/releases/latest");
      assert.equal(init.method, "HEAD");
      assert.equal(init.redirect, "manual");
      return new Response(null, {
        status: 302,
        headers: {
          Location: "https://github.com/HungNguyenThac/rem-graph/releases/tag/v0.61.0",
        },
      });
    },
  });
  const { env, seen } = makeAssetsEnv({ RELEASE_CACHE_TTL: "1800" });

  const first = await worker.fetch(
    new Request("https://remgraph.example/api/latest-release.json"),
    env,
  );
  assert.equal(first.status, 200);
  assert.equal(seen.length, 0);
  assert.equal(upstreamCalls, 1);
  assert.equal(first.headers.get("X-Robots-Tag"), "noindex, nofollow");
  assert.match(first.headers.get("Cache-Control") ?? "", /max-age=1800/);
  assert.deepEqual(await first.json(), {
    version: "v0.61.0",
    url: "https://github.com/HungNguyenThac/rem-graph/releases/tag/v0.61.0",
  });

  const second = await worker.fetch(
    new Request("https://remgraph.example/api/latest-release.json"),
    env,
  );
  assert.equal(second.status, 200);
  assert.equal(upstreamCalls, 1);
  assert.equal((await second.json()).version, "v0.61.0");
});

test("/api/latest-release.json returns 502 no-store when GitHub redirect is invalid", async () => {
  const cache = makeMemoryCache();
  const worker = createWorker({
    siteTarget: "production",
    cache,
    async fetchImpl() {
      return new Response(null, { status: 500 });
    },
  });
  const { env } = makeAssetsEnv();

  const res = await worker.fetch(
    new Request("https://remgraph.example/api/latest-release.json"),
    env,
  );
  assert.equal(res.status, 502);
  assert.equal(res.headers.get("Cache-Control"), "no-store");
});

test("MAINTENANCE_MODE=1 takes precedence over /api/latest-release.json", async () => {
  const worker = createWorker({ siteTarget: "production" });
  const { env } = makeAssetsEnv({ MAINTENANCE_MODE: "1" });

  const res = await worker.fetch(
    new Request("https://remgraph.example/api/latest-release.json"),
    env,
  );
  assert.equal(res.status, 503);
});
