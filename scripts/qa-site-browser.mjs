#!/usr/bin/env node
/**
 * Reusable browser QA smoke, journey, keyboard, reduced-motion, no-JS, and
 * structural accessibility suite for the RemGraph website (T9).
 *
 * Works against either a local built dist directory (via a cleanUrls HTTP
 * server) or any live staging/production --base-url after launch.
 *
 * Usage:
 *   node scripts/qa-site-browser.mjs --dist dist-production \
 *     --screenshots-dir ../tasks/rem-graph-website/qa-evidence \
 *     --report-json /tmp/qa-browser-report.json
 *   node scripts/qa-site-browser.mjs --base-url https://staging.remgraph.example
 */

import { mkdirSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import {
  checkDeepLinks,
  checkHomeMatrix,
  checkJourneys,
  checkKeyboardAndAria,
  checkNoJs,
  checkReducedMotion,
  checkScreenFigures,
} from "./qa_browser_checks.mjs";
import {
  loadOptionalModule,
  parseQaCliArgs,
  startCleanUrlsServer,
  writeJsonReport,
} from "./qa_site_lib.mjs";

const USAGE =
  "Usage: node scripts/qa-site-browser.mjs [--dist <dir> | --base-url <url>] [--screenshots-dir <dir>] [--report-json <file>]";

function parseArgs(argv) {
  return parseQaCliArgs(argv, {
    usage: USAGE,
    extraFlags: {
      screenshotsDir: { flag: "--screenshots-dir", defaultValue: null },
    },
  });
}

async function runSuite(options) {
  const playwright = await loadOptionalModule("playwright", {
    envVar: "PLAYWRIGHT_MODULE",
    npxSubpath: path.join("playwright", "index.mjs"),
  });

  let server = null;
  let baseUrl = options.baseUrl;
  if (!baseUrl) {
    server = await startCleanUrlsServer(options.dist);
    baseUrl = server.url;
  }
  const origin = new URL(baseUrl).origin;

  if (options.screenshotsDir) {
    mkdirSync(options.screenshotsDir, { recursive: true });
  }

  const results = [];
  const screenshots = [];

  function record(name, passed, details) {
    results.push({ name, passed, details });
    const icon = passed ? "PASS" : "FAIL";
    console.log(`[${icon}] ${name}${passed ? "" : ` — ${JSON.stringify(details)}`}`);
  }

  const browser = await playwright.chromium.launch({ headless: true });
  const ctx = {
    browser,
    baseUrl,
    origin,
    screenshotsDir: options.screenshotsDir,
    screenshots,
    record,
  };

  try {
    await checkHomeMatrix(ctx);
    await checkScreenFigures(ctx);
    await checkJourneys(ctx);
    await checkDeepLinks(ctx);
    await checkKeyboardAndAria(ctx);
    await checkReducedMotion(ctx);
    await checkNoJs(ctx);
  } finally {
    await browser.close();
    if (server) {
      await server.close();
    }
  }

  const passedCount = results.filter((r) => r.passed).length;
  const failedCount = results.length - passedCount;
  const summary = {
    baseUrl: options.baseUrl ?? `local-cleanUrls(${options.dist})`,
    timestamp: new Date().toISOString(),
    totalChecks: results.length,
    passedCount,
    failedCount,
    screenshots,
    results,
  };

  writeJsonReport(options.reportJson, summary);

  console.log(
    `\nBrowser QA summary: ${passedCount}/${results.length} passed, ${failedCount} failed.`,
  );
  if (failedCount > 0) {
    process.exit(1);
  }
}

const opts = parseArgs(process.argv.slice(2));
if (opts.help) {
  console.log(USAGE);
  process.exit(0);
}
runSuite(opts).catch((err) => {
  console.error(err);
  process.exit(1);
});
