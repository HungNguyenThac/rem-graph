import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { gunzipSync } from "node:zlib";
import {
  PERFORMANCE_BUDGETS,
  computeMedian,
  createCleanUrlsRequestHandler,
  resolveCleanUrlPath,
  summarizeLighthouseRuns,
} from "../qa_site_lib.mjs";

function makeFixtureDist() {
  const dir = mkdtempSync(path.join(os.tmpdir(), "rem-graph-qa-dist-"));
  mkdirSync(path.join(dir, "en", "docs", "reference"), { recursive: true });
  mkdirSync(path.join(dir, "vi", "docs"), { recursive: true });
  mkdirSync(path.join(dir, "assets"), { recursive: true });

  writeFileSync(path.join(dir, "index.html"), "<!doctype html><h1>ZH Home</h1>", "utf-8");
  writeFileSync(path.join(dir, "404.html"), "<!doctype html><h1>404 Not Found</h1>", "utf-8");
  writeFileSync(
    path.join(dir, "en", "docs", "reference", "cli.html"),
    "<!doctype html><h1>CLI Reference</h1>",
    "utf-8",
  );
  writeFileSync(
    path.join(dir, "vi", "docs", "index.html"),
    "<!doctype html><h1>VI Docs</h1>",
    "utf-8",
  );
  writeFileSync(path.join(dir, "assets", "app.js"), "console.log('ok');", "utf-8");
  return dir;
}

function dispatchHandler(handler, url, method = "GET", reqHeaders = {}) {
  let status = 0;
  let headers = {};
  const chunks = [];
  const res = {
    writeHead(code, hdrs = {}) {
      status = code;
      headers = Object.fromEntries(
        Object.entries(hdrs).map(([key, value]) => [key.toLowerCase(), value]),
      );
    },
    end(chunk) {
      if (chunk !== undefined) {
        chunks.push(Buffer.isBuffer(chunk) ? chunk : Buffer.from(String(chunk), "utf-8"));
      }
    },
  };
  handler({ method, url, headers: reqHeaders }, res);
  const rawBody = Buffer.concat(chunks);
  return { status, headers, rawBody, body: rawBody.toString("utf-8") };
}

test("resolveCleanUrlPath resolves root, cleanUrls HTML, directory redirects, assets, and 404s", () => {
  const dist = makeFixtureDist();
  try {
    const root = resolveCleanUrlPath(dist, "/");
    assert.equal(root.status, 200);
    assert.equal(root.filePath, path.join(dist, "index.html"));

    const deep = resolveCleanUrlPath(dist, "/en/docs/reference/cli");
    assert.equal(deep.status, 200);
    assert.equal(deep.filePath, path.join(dist, "en", "docs", "reference", "cli.html"));

    const dirRedirect = resolveCleanUrlPath(dist, "/vi/docs");
    assert.equal(dirRedirect.status, 301);
    assert.equal(dirRedirect.redirect, "/vi/docs/");

    const dirIndex = resolveCleanUrlPath(dist, "/vi/docs/");
    assert.equal(dirIndex.status, 200);
    assert.equal(dirIndex.filePath, path.join(dist, "vi", "docs", "index.html"));

    const asset = resolveCleanUrlPath(dist, "/assets/app.js");
    assert.equal(asset.status, 200);
    assert.equal(asset.filePath, path.join(dist, "assets", "app.js"));

    const missing = resolveCleanUrlPath(dist, "/en/docs/does-not-exist");
    assert.equal(missing.status, 404);
    assert.equal(missing.filePath, path.join(dist, "404.html"));
  } finally {
    rmSync(dist, { recursive: true, force: true });
  }
});

test("resolveCleanUrlPath rejects path traversal and malformed encodings", () => {
  const dist = makeFixtureDist();
  try {
    assert.equal(resolveCleanUrlPath(dist, "/../package.json").status, 400);
    assert.equal(resolveCleanUrlPath(dist, "/%2e%2e/package.json").status, 400);
    assert.equal(resolveCleanUrlPath(dist, "/%E0%A4%A").status, 400);
    assert.equal(resolveCleanUrlPath(dist, "/foo\\bar").status, 400);
  } finally {
    rmSync(dist, { recursive: true, force: true });
  }
});

test("createCleanUrlsRequestHandler serves cleanUrls HTML, redirects bare directories, and returns 404 on unknown routes", () => {
  const dist = makeFixtureDist();
  try {
    const handler = createCleanUrlsRequestHandler(dist);

    const cli = dispatchHandler(handler, "/en/docs/reference/cli");
    assert.equal(cli.status, 200);
    assert.match(cli.headers["content-type"] ?? "", /text\/html/);
    assert.match(cli.body, /CLI Reference/);

    const head = dispatchHandler(handler, "/en/docs/reference/cli", "HEAD");
    assert.equal(head.status, 200);
    assert.equal(head.body, "");

    const bareDir = dispatchHandler(handler, "/vi/docs?ref=nav");
    assert.equal(bareDir.status, 301);
    assert.equal(bareDir.headers.location, "/vi/docs/?ref=nav");

    const asset = dispatchHandler(handler, "/assets/app.js");
    assert.equal(asset.status, 200);
    assert.match(asset.headers["content-type"] ?? "", /javascript/);
    assert.match(asset.headers["cache-control"] ?? "", /immutable/);

    const missing = dispatchHandler(handler, "/no-such-page");
    assert.equal(missing.status, 404);
    assert.match(missing.body, /404 Not Found/);

    const badMethod = dispatchHandler(handler, "/", "POST");
    assert.equal(badMethod.status, 405);

    const gzipped = dispatchHandler(handler, "/en/docs/reference/cli", "GET", {
      "accept-encoding": "gzip, deflate, br",
    });
    assert.equal(gzipped.status, 200);
    assert.equal(gzipped.headers["content-encoding"], "gzip");
    assert.equal(gzipped.headers.vary, "Accept-Encoding");
    assert.match(gunzipSync(gzipped.rawBody).toString("utf-8"), /CLI Reference/);
  } finally {
    rmSync(dist, { recursive: true, force: true });
  }
});

test("computeMedian and summarizeLighthouseRuns enforce non-negotiable LCP and CLS budgets", () => {
  assert.equal(computeMedian([2400, 1200, 1800]), 1800);
  assert.equal(computeMedian([0.02, 0.08, 0.04, 0.06]), 0.05);
  assert.equal(PERFORMANCE_BUDGETS.lcpMs, 2500);
  assert.equal(PERFORMANCE_BUDGETS.cls, 0.1);

  const passing = summarizeLighthouseRuns([
    {
      lcpMs: 1650,
      cls: 0.01,
      performanceScore: 0.96,
      accessibilityScore: 1,
      bestPracticesScore: 1,
      seoScore: 1,
    },
    {
      lcpMs: 1450,
      cls: 0.02,
      performanceScore: 0.97,
      accessibilityScore: 1,
      bestPracticesScore: 1,
      seoScore: 1,
    },
    {
      lcpMs: 1900,
      cls: 0.0,
      performanceScore: 0.95,
      accessibilityScore: 1,
      bestPracticesScore: 1,
      seoScore: 1,
    },
  ]);
  assert.equal(passing.passedBudgets, true);
  assert.equal(passing.medianLcpMs, 1650);
  assert.equal(passing.medianCls, 0.01);

  const failing = summarizeLighthouseRuns([
    {
      lcpMs: 2900,
      cls: 0.14,
      performanceScore: 0.72,
      accessibilityScore: 0.95,
      bestPracticesScore: 1,
      seoScore: 1,
    },
    {
      lcpMs: 2600,
      cls: 0.12,
      performanceScore: 0.75,
      accessibilityScore: 0.95,
      bestPracticesScore: 1,
      seoScore: 1,
    },
    {
      lcpMs: 2200,
      cls: 0.08,
      performanceScore: 0.85,
      accessibilityScore: 0.95,
      bestPracticesScore: 1,
      seoScore: 1,
    },
  ]);
  assert.equal(failing.passedBudgets, false);
  assert.equal(failing.budgetFailures.length, 2);
  assert.match(failing.budgetFailures[0], /LCP 2600ms exceeds budget 2500ms/);
  assert.match(failing.budgetFailures[1], /CLS 0\.1200 exceeds budget 0\.1/);
});
