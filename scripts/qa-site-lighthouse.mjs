#!/usr/bin/env node
/**
 * Runs repeatable mobile Lighthouse + CWV lab audits (median of 3 runs with
 * identical configuration) for RemGraph (T9).
 *
 * Non-negotiable lab targets from tasks/rem-graph-website/todo.md:
 *   - median LCP <= 2500 ms
 *   - median CLS <= 0.1
 *   - zero Lighthouse accessibility failures across every run (100/100)
 *
 * Loads the official `lighthouse` + `puppeteer` packages first when available,
 * and falls back to an offline `chrome-devtools-mcp` bundle when running in an
 * isolated local environment without a standalone `lighthouse` install. When a
 * Lighthouse runner does not emit trace-based numeric LCP, each run also
 * collects real Chromium LCP/FCP/CLS via CDP under Lighthouse's mobile
 * Slow-4G + 4x CPU throttling profile (412x823, DPR 1.75, 150ms RTT,
 * 1.6 Mbps down, 750 kbps up).
 *
 * Usage:
 *   node scripts/qa-site-lighthouse.mjs --dist dist-production --runs 3 \
 *     --report-json /tmp/qa-lighthouse-report.json
 *   node scripts/qa-site-lighthouse.mjs --base-url https://staging.remgraph.example --runs 3
 */

import path from "node:path";
import process from "node:process";
import {
  PERFORMANCE_BUDGETS,
  extractFailingAudits,
  loadOptionalModule,
  mergeFailingAudits,
  parseQaCliArgs,
  startCleanUrlsServer,
  summarizeLighthouseRuns,
  writeJsonReport,
} from "./qa_site_lib.mjs";

const MOBILE_UA =
  "Mozilla/5.0 (Linux; Android 11; moto g power (2022)) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Mobile Safari/537.36";

const MOBILE_SCREEN = Object.freeze({
  mobile: true,
  width: 412,
  height: 823,
  deviceScaleFactor: 1.75,
  disabled: false,
});

// Matches Lighthouse's mobile Slow 4G lab profile (devtools throttling constants).
const MOBILE_CDP_THROTTLING = Object.freeze({
  cpuSlowdownMultiplier: 4,
  latencyMs: 150,
  downloadBytesPerSec: Math.round((1.6 * 1024 * 1024) / 8),
  uploadBytesPerSec: Math.round((750 * 1024) / 8),
});

const DEFAULT_PATHS = ["/", "/en/", "/vi/", "/en/docs/guide/install", "/en/docs/guide/viewer"];
const USAGE =
  "Usage: node scripts/qa-site-lighthouse.mjs [--dist <dir> | --base-url <url>] [--runs 3] [--paths /,/en/,/vi/] [--report-json <file>]";

function parseArgs(argv) {
  return parseQaCliArgs(argv, {
    usage: USAGE,
    extraFlags: {
      runs: {
        flag: "--runs",
        defaultValue: 3,
        parse(raw) {
          const parsed = Number.parseInt(raw, 10);
          if (!Number.isInteger(parsed) || parsed < 1) {
            throw new Error(`--runs must be a positive integer, got: ${raw}`);
          }
          return parsed;
        },
      },
      paths: {
        flag: "--paths",
        defaultValue: DEFAULT_PATHS,
        parse(raw) {
          const parsed = raw
            .split(",")
            .map((p) => p.trim())
            .filter(Boolean);
          if (parsed.length === 0) {
            throw new Error("--paths must include at least one path");
          }
          return parsed;
        },
      },
    },
  });
}

async function resolveChromeExecutable() {
  if (process.env.CHROME_PATH) {
    return process.env.CHROME_PATH;
  }
  try {
    const pw = await loadOptionalModule("playwright", {
      envVar: "PLAYWRIGHT_MODULE",
      npxSubpath: path.join("playwright", "index.mjs"),
    });
    return pw.chromium.executablePath();
  } catch {
    return undefined;
  }
}

function buildChromeLaunchArgs() {
  const args = [];
  if (process.platform === "linux") {
    args.push("--disable-dev-shm-usage");
  }
  const needsNoSandbox =
    process.env.QA_CHROME_NO_SANDBOX === "1" ||
    (process.platform === "linux" &&
      typeof process.getuid === "function" &&
      process.getuid() === 0);
  if (needsNoSandbox) {
    args.push("--no-sandbox");
  }
  return args;
}

async function loadLighthouseRunner() {
  // 1. Prefer official `lighthouse` + `puppeteer` / `puppeteer-core` packages when installed.
  try {
    const lhMod = await loadOptionalModule("lighthouse", {
      envVar: "LIGHTHOUSE_MODULE",
      npxSubpath: path.join("lighthouse", "core", "index.js"),
    });
    const lighthouseFn = lhMod.default ?? lhMod;
    if (typeof lighthouseFn === "function") {
      let puppeteerMod = null;
      for (const pkg of ["puppeteer", "puppeteer-core"]) {
        try {
          puppeteerMod = await loadOptionalModule(pkg, {
            envVar: "PUPPETEER_MODULE",
            npxSubpath: path.join(pkg, "lib", "esm", "puppeteer", `${pkg}.js`),
          });
          break;
        } catch {
          // Try next Puppeteer package
        }
      }
      const puppeteer = puppeteerMod?.default ?? puppeteerMod;
      if (puppeteer?.launch) {
        return {
          provider: "lighthouse",
          puppeteer,
          runNavigation: (page, targetUrl, flags) =>
            lighthouseFn(targetUrl, flags, undefined, page),
        };
      }
    }
  } catch {
    // Fall back to offline chrome-devtools-mcp bundle below.
  }

  // 2. Fallback: offline chrome-devtools-mcp Lighthouse bundle.
  try {
    const mcpBundle = await loadOptionalModule(
      "chrome-devtools-mcp/build/src/third_party/index.js",
      {
        envVar: "LIGHTHOUSE_MCP_BUNDLE",
        npxSubpath: path.join("chrome-devtools-mcp", "build", "src", "third_party", "index.js"),
      },
    );
    const { puppeteer, lighthouseNavigation } = mcpBundle;
    if (puppeteer?.launch && typeof lighthouseNavigation === "function") {
      return {
        provider: "chrome-devtools-mcp-bundle",
        puppeteer,
        runNavigation: (page, targetUrl, flags) => lighthouseNavigation(page, targetUrl, { flags }),
      };
    }
  } catch {
    // Surface actionable error below.
  }

  throw new Error(
    'Could not load a Lighthouse runner. Install "lighthouse" and "puppeteer" (or set LIGHTHOUSE_MODULE + PUPPETEER_MODULE, or LIGHTHOUSE_MCP_BUNDLE for offline bundle fallback).',
  );
}

async function measureMobileCwvWithCdp(browser, targetUrl) {
  const context = await browser.createBrowserContext();
  const page = await context.newPage();
  try {
    await page.setUserAgent(MOBILE_UA);
    await page.setViewport({
      width: MOBILE_SCREEN.width,
      height: MOBILE_SCREEN.height,
      deviceScaleFactor: MOBILE_SCREEN.deviceScaleFactor,
      isMobile: true,
      hasTouch: true,
    });

    const cdp = await page.createCDPSession();
    await cdp.send("Network.enable");
    await cdp.send("Network.setCacheDisabled", { cacheDisabled: true });
    await cdp.send("Network.emulateNetworkConditions", {
      offline: false,
      latency: MOBILE_CDP_THROTTLING.latencyMs,
      downloadThroughput: MOBILE_CDP_THROTTLING.downloadBytesPerSec,
      uploadThroughput: MOBILE_CDP_THROTTLING.uploadBytesPerSec,
      connectionType: "cellular4g",
    });
    await cdp.send("Emulation.setCPUThrottlingRate", {
      rate: MOBILE_CDP_THROTTLING.cpuSlowdownMultiplier,
    });

    await page.evaluateOnNewDocument(() => {
      window.__rgCwv = { lcpMs: null, lcpElement: null, fcpMs: null, cls: 0 };
      let sessionValue = 0;
      let sessionEntries = [];

      new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          window.__rgCwv.lcpMs = entry.startTime;
          const el = entry.element;
          window.__rgCwv.lcpElement = el
            ? `${el.tagName.toLowerCase()}${el.id ? `#${el.id}` : ""}${
                typeof el.className === "string" && el.className.trim()
                  ? `.${el.className.trim().split(/\s+/).slice(0, 2).join(".")}`
                  : ""
              }`
            : null;
        }
      }).observe({ type: "largest-contentful-paint", buffered: true });

      new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          if (entry.name === "first-contentful-paint") {
            window.__rgCwv.fcpMs = entry.startTime;
          }
        }
      }).observe({ type: "paint", buffered: true });

      new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          if (entry.hadRecentInput) continue;
          const first = sessionEntries[0];
          const last = sessionEntries[sessionEntries.length - 1];
          if (
            sessionValue &&
            last &&
            first &&
            entry.startTime - last.startTime < 1000 &&
            entry.startTime - first.startTime < 5000
          ) {
            sessionValue += entry.value;
            sessionEntries.push(entry);
          } else {
            sessionValue = entry.value;
            sessionEntries = [entry];
          }
          if (sessionValue > window.__rgCwv.cls) {
            window.__rgCwv.cls = sessionValue;
          }
        }
      }).observe({ type: "layout-shift", buffered: true });
    });

    await page.goto(targetUrl, { waitUntil: "networkidle0", timeout: 30_000 });
    await page.evaluate(() => document.fonts.ready);
    // Allow hydration and any post-load paint/layout shifts to settle
    await new Promise((resolve) => setTimeout(resolve, 600));
    const cwv = await page.evaluate(() => window.__rgCwv);
    return {
      lcpMs: cwv.lcpMs,
      lcpElement: cwv.lcpElement,
      fcpMs: cwv.fcpMs,
      cls: cwv.cls,
    };
  } finally {
    await page.close();
    await context.close();
  }
}

async function runLighthouseSuite(options) {
  const { provider, puppeteer, runNavigation } = await loadLighthouseRunner();

  let server = null;
  let baseUrl = options.baseUrl;
  if (!baseUrl) {
    server = await startCleanUrlsServer(options.dist);
    baseUrl = server.url;
  }

  const executablePath = await resolveChromeExecutable();
  const browser = await puppeteer.launch({
    headless: true,
    executablePath,
    args: buildChromeLaunchArgs(),
  });

  const lighthouseFlags = {
    formFactor: "mobile",
    screenEmulation: MOBILE_SCREEN,
    emulatedUserAgent: MOBILE_UA,
    maxWaitForLoad: 30_000,
  };

  const pageSummaries = [];
  let anyFailure = false;
  let lcpSource = "lighthouse";

  try {
    for (const routePath of options.paths) {
      const targetUrl = `${baseUrl}${routePath.startsWith("/") ? routePath : `/${routePath}`}`;
      const runs = [];
      const perRunA11yFailures = [];
      const perRunBpFailures = [];
      const perRunSeoFailures = [];

      for (let runIdx = 0; runIdx < options.runs; runIdx += 1) {
        const lhContext = await browser.createBrowserContext();
        const lhPage = await lhContext.newPage();
        let lhr;
        try {
          const result = await runNavigation(lhPage, targetUrl, lighthouseFlags);
          lhr = result?.lhr;
          if (!lhr) {
            throw new Error(`Lighthouse returned empty LHR for ${targetUrl} (run ${runIdx + 1})`);
          }
        } finally {
          await lhPage.close();
          await lhContext.close();
        }

        const lhLcpMs = lhr.audits?.["largest-contentful-paint"]?.numericValue;
        const lhCls = lhr.audits?.["cumulative-layout-shift"]?.numericValue;
        let lcpMs = lhLcpMs;
        let cls = lhCls;
        let fcpMs = lhr.audits?.["first-contentful-paint"]?.numericValue ?? null;
        let lcpElement = null;

        if (typeof lcpMs !== "number" || !Number.isFinite(lcpMs)) {
          lcpSource = "cdp-mobile-slow4g-4xcpu";
          const cwv = await measureMobileCwvWithCdp(browser, targetUrl);
          lcpMs = cwv.lcpMs;
          fcpMs = cwv.fcpMs;
          lcpElement = cwv.lcpElement;
          // Use the stricter (higher) CLS between Lighthouse and CDP throttled run
          if (typeof cls === "number" && Number.isFinite(cls)) {
            cls = Math.max(cls, cwv.cls);
          } else {
            cls = cwv.cls;
          }
        }

        runs.push({
          run: runIdx + 1,
          lcpMs,
          lcpElement,
          fcpMs,
          cls,
          lhCls: typeof lhCls === "number" ? lhCls : null,
          performanceScore: lhr.categories?.performance?.score ?? 0,
          accessibilityScore: lhr.categories?.accessibility?.score ?? 0,
          bestPracticesScore: lhr.categories?.["best-practices"]?.score ?? 0,
          seoScore: lhr.categories?.seo?.score ?? 0,
        });
        perRunA11yFailures.push(extractFailingAudits(lhr, "accessibility"));
        perRunBpFailures.push(extractFailingAudits(lhr, "best-practices"));
        perRunSeoFailures.push(extractFailingAudits(lhr, "seo"));
      }

      const summary = summarizeLighthouseRuns(runs, PERFORMANCE_BUDGETS);
      const a11yFailures = mergeFailingAudits(perRunA11yFailures);
      const bestPracticeFailures = mergeFailingAudits(perRunBpFailures);
      const seoFailures = mergeFailingAudits(perRunSeoFailures);
      const passedAll = summary.passedBudgets && a11yFailures.length === 0;
      if (!passedAll) {
        anyFailure = true;
      }

      const entry = {
        path: routePath,
        runs,
        summary,
        a11yFailures,
        bestPracticeFailures,
        seoFailures,
        passedAll,
      };
      pageSummaries.push(entry);

      const status = passedAll ? "PASS" : "FAIL";
      console.log(
        `[${status}] ${routePath} (median of ${options.runs} mobile runs): ` +
          `LCP=${Math.round(summary.medianLcpMs)}ms (<=2500ms), ` +
          `CLS=${summary.medianCls.toFixed(4)} (<=0.1), ` +
          `A11y=${Math.round(summary.medianAccessibility * 100)} (min=${Math.round(summary.minAccessibility * 100)}), ` +
          `BP=${Math.round(summary.medianBestPractices * 100)}, ` +
          `SEO=${Math.round(summary.medianSeo * 100)}`,
      );
      if (summary.budgetFailures.length > 0) {
        console.log(`  Budget failures: ${summary.budgetFailures.join("; ")}`);
      }
      if (a11yFailures.length > 0) {
        console.log(`  A11y failures: ${JSON.stringify(a11yFailures)}`);
      }
    }
  } finally {
    await browser.close();
    if (server) {
      await server.close();
    }
  }

  const report = {
    baseUrl: options.baseUrl ?? `local-cleanUrls(${options.dist})`,
    timestamp: new Date().toISOString(),
    device: "mobile",
    provider,
    runsPerPage: options.runs,
    lcpSource,
    budgets: PERFORMANCE_BUDGETS,
    config: {
      formFactor: lighthouseFlags.formFactor,
      screenEmulation: MOBILE_SCREEN,
      cdpThrottling: MOBILE_CDP_THROTTLING,
    },
    pages: pageSummaries,
    passedAll: !anyFailure,
  };

  writeJsonReport(options.reportJson, report);

  if (anyFailure) {
    process.exit(1);
  }
}

const opts = parseArgs(process.argv.slice(2));
if (opts.help) {
  console.log(USAGE);
  process.exit(0);
}
runLighthouseSuite(opts).catch((err) => {
  console.error(err);
  process.exit(1);
});
