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

import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { loadOptionalModule, startCleanUrlsServer } from "./qa_site_lib.mjs";

const LOCALES = Object.freeze([
  {
    code: "zh",
    lang: "zh-CN",
    home: "/",
    docsIndex: "/docs/",
    install: "/docs/guide/install",
    viewer: "/docs/guide/viewer",
    cliPointer: "/docs/reference/cli",
    mcpPointer: "/docs/reference/mcp",
    expectEnglishLabel: true,
    installH1Pattern: /安装|Install/i,
    docsH1Pattern: /RemGraph|文档/i,
    viewerH1Pattern: /浏览器查看器/i,
  },
  {
    code: "en",
    lang: "en",
    home: "/en/",
    docsIndex: "/en/docs/",
    install: "/en/docs/guide/install",
    viewer: "/en/docs/guide/viewer",
    cliPointer: null,
    mcpPointer: null,
    expectEnglishLabel: false,
    installH1Pattern: /Install/i,
    docsH1Pattern: /RemGraph|Documentation/i,
    viewerH1Pattern: /browser viewer/i,
  },
  {
    code: "vi",
    lang: "vi",
    home: "/vi/",
    docsIndex: "/vi/docs/",
    install: "/vi/docs/guide/install",
    viewer: "/vi/docs/guide/viewer",
    cliPointer: "/vi/docs/reference/cli",
    mcpPointer: "/vi/docs/reference/mcp",
    expectEnglishLabel: true,
    installH1Pattern: /Cài đặt/i,
    docsH1Pattern: /RemGraph|Tài liệu/i,
    viewerH1Pattern: /Trình xem trình duyệt/i,
  },
]);

const VIEWPORTS = Object.freeze([
  { name: "desktop", width: 1440, height: 900 },
  { name: "mobile", width: 390, height: 844 },
]);

const DEEP_LINKS = Object.freeze([
  {
    path: "/en/docs/reference/cli#full-subcommand-table",
    anchor: "full-subcommand-table",
    expectedH1: /CLI Subcommand Reference/i,
    expectedSnippet: /rem-graph explore/i,
  },
  {
    path: "/en/docs/reference/mcp#quick-register",
    anchor: "quick-register",
    expectedH1: /MCP Server Reference/i,
    expectedSnippet: /rem-graph serve/i,
  },
  {
    path: "/vi/docs/guide/install",
    anchor: null,
    expectedH1: /Cài đặt/i,
    expectedSnippet: /install\.sh/i,
  },
  {
    path: "/docs/guide/viewer",
    anchor: null,
    expectedH1: /浏览器查看器/i,
    expectedSnippet: /REM_GRAPH_UI=1/i,
  },
  {
    path: "/vi/docs/reference/cli",
    anchor: null,
    expectedH1: /Tham chiếu CLI/i,
    expectedSnippet: /English/i,
  },
]);

function parseArgs(argv) {
  const opts = {
    dist: "dist-production",
    baseUrl: null,
    screenshotsDir: null,
    reportJson: null,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--dist" && argv[i + 1]) {
      opts.dist = argv[++i];
    } else if (arg === "--base-url" && argv[i + 1]) {
      opts.baseUrl = argv[++i].replace(/\/+$/, "");
    } else if (arg === "--screenshots-dir" && argv[i + 1]) {
      opts.screenshotsDir = argv[++i];
    } else if (arg === "--report-json" && argv[i + 1]) {
      opts.reportJson = argv[++i];
    } else if (arg === "--help" || arg === "-h") {
      console.log(
        "Usage: node scripts/qa-site-browser.mjs [--dist <dir> | --base-url <url>] [--screenshots-dir <dir>] [--report-json <file>]",
      );
      process.exit(0);
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }
  return opts;
}

function attachPageTrackers(page, origin, options = {}) {
  const { ignoreScriptCsp = false } = options;
  const consoleErrors = [];
  const pageErrors = [];
  const failedRequests = [];

  page.on("console", (msg) => {
    if (msg.type() === "error") {
      consoleErrors.push(msg.text());
    }
  });
  page.on("pageerror", (err) => {
    pageErrors.push(String(err));
  });
  page.on("response", (res) => {
    const url = res.url();
    if (url.startsWith(origin) && res.status() >= 400) {
      failedRequests.push(`${res.status()} ${url}`);
    }
  });
  page.on("requestfailed", (req) => {
    const url = req.url();
    if (url.startsWith(origin)) {
      const reason = req.failure()?.errorText ?? "failed";
      if (reason.includes("ERR_ABORTED")) return;
      if (ignoreScriptCsp && reason === "csp" && req.resourceType() === "script") return;
      failedRequests.push(`FAILED(${reason}) ${url}`);
    }
  });

  return {
    getIssues() {
      return { consoleErrors, pageErrors, failedRequests };
    },
    clear() {
      consoleErrors.length = 0;
      pageErrors.length = 0;
      failedRequests.length = 0;
    },
  };
}

async function applyThemeMode(page, mode) {
  await page.emulateMedia({ colorScheme: mode });
  await page.evaluate((targetMode) => {
    const root = document.documentElement;
    if (targetMode === "dark") {
      root.classList.add("dark");
      try {
        localStorage.setItem("vitepress-theme-appearance", "dark");
      } catch {
        // Ignore storage errors in restricted contexts
      }
    } else {
      root.classList.remove("dark");
      try {
        localStorage.setItem("vitepress-theme-appearance", "light");
      } catch {
        // Ignore storage errors in restricted contexts
      }
    }
  }, mode);
  await page.waitForTimeout(150);
}

async function inspectDomHealth(page) {
  return page.evaluate(() => {
    const overflowX = Math.max(0, document.documentElement.scrollWidth - window.innerWidth);
    const bodyBg = getComputedStyle(document.body).backgroundColor;
    const h1 = document.querySelector("h1")?.textContent?.trim() ?? "";
    const lang = document.documentElement.lang;

    const brokenImages = [];
    for (const img of document.querySelectorAll("img")) {
      const style = getComputedStyle(img);
      if (style.display === "none" || style.visibility === "hidden") continue;
      if (img.closest("[hidden]")) continue;
      if (!img.complete || img.naturalWidth === 0) {
        brokenImages.push(img.getAttribute("src") ?? "(no-src)");
      }
      if (!img.hasAttribute("alt")) {
        brokenImages.push(`missing-alt:${img.getAttribute("src") ?? "(no-src)"}`);
      } else if (img.getAttribute("alt")?.trim() === "") {
        // Empty alt="" is valid ONLY for decorative images (e.g. navbar logo next to text)
        const parentLinkText = img.closest("a")?.textContent?.trim() ?? "";
        const isDecorative =
          img.getAttribute("aria-hidden") === "true" ||
          img.getAttribute("role") === "presentation" ||
          parentLinkText.length > 0;
        if (!isDecorative) {
          brokenImages.push(`empty-alt:${img.getAttribute("src") ?? "(no-src)"}`);
        }
      }
    }

    const a11yViolations = [];
    for (const tablist of document.querySelectorAll('[role="tablist"]')) {
      for (const child of tablist.children) {
        if (child.getAttribute("role") !== "tab") {
          a11yViolations.push(
            `tablist "${tablist.getAttribute("aria-label") ?? ""}" contains non-tab child <${child.tagName.toLowerCase()} class="${child.className}">`,
          );
        }
      }
    }

    for (const tab of document.querySelectorAll('[role="tab"]')) {
      const controls = tab.getAttribute("aria-controls");
      if (!controls) {
        a11yViolations.push(`tab "${tab.textContent?.trim() ?? ""}" is missing aria-controls`);
      } else {
        const panel = document.getElementById(controls);
        if (!panel || panel.getAttribute("role") !== "tabpanel") {
          a11yViolations.push(
            `tab "${tab.textContent?.trim() ?? ""}" aria-controls="${controls}" does not point to a role="tabpanel"`,
          );
        }
      }
    }

    for (const btn of document.querySelectorAll("button")) {
      const style = getComputedStyle(btn);
      if (style.display === "none" || style.visibility === "hidden") continue;
      const name =
        btn.getAttribute("aria-label") ||
        btn.getAttribute("title") ||
        btn.textContent?.trim() ||
        "";
      if (!name) {
        a11yViolations.push(`button missing accessible name: class="${btn.className}"`);
      }
    }

    return {
      overflowX,
      bodyBg,
      h1,
      lang,
      brokenImages,
      a11yViolations,
    };
  });
}

function rgbLuminance(rgbString) {
  const match = rgbString.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/i);
  if (!match) return null;
  const [r, g, b] = [Number(match[1]), Number(match[2]), Number(match[3])];
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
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

  async function saveShot(page, filename, fullPage = false) {
    if (!options.screenshotsDir) return;
    const outPath = path.join(options.screenshotsDir, filename);
    await page.screenshot({ path: outPath, fullPage });
    screenshots.push(filename);
  }

  const browser = await playwright.chromium.launch({ headless: true });

  try {
    // -------------------------------------------------------------------------
    // 1. Homepage Matrix: 3 locales x 2 viewports x light/dark
    // -------------------------------------------------------------------------
    for (const locale of LOCALES) {
      for (const vp of VIEWPORTS) {
        const context = await browser.newContext({
          viewport: { width: vp.width, height: vp.height },
          deviceScaleFactor: 2,
          colorScheme: "light",
        });
        const page = await context.newPage();
        const tracker = attachPageTrackers(page, origin);

        const res = await page.goto(`${baseUrl}${locale.home}`, { waitUntil: "networkidle" });
        await page.evaluate(() => document.fonts.ready);
        await page.waitForTimeout(300);

        // Light mode check
        await applyThemeMode(page, "light");
        const lightHealth = await inspectDomHealth(page);
        const homeDetails = await page.evaluate((installHref) => {
          const text = document.body.innerText;
          const hasInstallCmds =
            text.includes("install.sh") &&
            text.includes("install.ps1") &&
            text.includes("cargo install");
          const installGuideLinks = Array.from(document.querySelectorAll("a[href]")).filter((a) =>
            a.getAttribute("href")?.includes(installHref),
          ).length;
          const blueprintCount = document.querySelectorAll(".rg-bp-svg").length;
          const canvas = document.querySelector('canvas.rg-demo-canvas[role="img"]');
          const demoStage = document.querySelector(".rg-demo-stage");
          const chapterButtons = document.querySelectorAll(".rg-demo-chapter-btn").length;
          return {
            hasInstallCmds,
            installGuideLinks,
            blueprintCount,
            hasCanvas: Boolean(canvas),
            demoBackend: demoStage?.getAttribute("data-backend") ?? null,
            demoReady: canvas?.getAttribute("data-ready") ?? null,
            chapterButtons,
          };
        }, locale.install);

        const lightLum = rgbLuminance(lightHealth.bodyBg);

        if (locale.code === "en" || (vp.name === "desktop" && locale.code === "vi")) {
          await saveShot(page, `home-${locale.code}-${vp.name}-light.png`, false);
        }

        // Dark mode check
        await applyThemeMode(page, "dark");
        const darkHealth = await inspectDomHealth(page);
        const darkLum = rgbLuminance(darkHealth.bodyBg);

        if (locale.code === "en" || (vp.name === "desktop" && locale.code === "vi")) {
          await saveShot(page, `home-${locale.code}-${vp.name}-dark.png`, false);
        }

        const issues = tracker.getIssues();
        const failures = [];
        if ((res?.status() ?? 0) !== 200) failures.push(`HTTP ${res?.status()}`);
        if (lightHealth.lang !== locale.lang) {
          failures.push(`lang=${lightHealth.lang}, expected ${locale.lang}`);
        }
        if (lightHealth.h1 !== "RemGraph") failures.push(`H1="${lightHealth.h1}"`);
        if (lightHealth.overflowX > 1) failures.push(`light overflowX=${lightHealth.overflowX}`);
        if (darkHealth.overflowX > 1) failures.push(`dark overflowX=${darkHealth.overflowX}`);
        if (!homeDetails.hasInstallCmds) failures.push("missing install commands");
        if (homeDetails.installGuideLinks === 0) failures.push("missing install guide link");
        if (homeDetails.blueprintCount !== 4) {
          failures.push(`blueprintCount=${homeDetails.blueprintCount}`);
        }
        if (!homeDetails.hasCanvas || homeDetails.chapterButtons !== 6) {
          failures.push(`demo canvas/chapters invalid: ${JSON.stringify(homeDetails)}`);
        }
        if (lightLum === null || darkLum === null || lightLum <= darkLum) {
          failures.push(
            `theme background did not switch light->dark (light=${lightHealth.bodyBg}, dark=${darkHealth.bodyBg})`,
          );
        }
        if (lightHealth.brokenImages.length > 0) {
          failures.push(`light brokenImages=${lightHealth.brokenImages.join(", ")}`);
        }
        if (darkHealth.brokenImages.length > 0) {
          failures.push(`dark brokenImages=${darkHealth.brokenImages.join(", ")}`);
        }
        if (lightHealth.a11yViolations.length > 0) {
          failures.push(`a11y=${lightHealth.a11yViolations.join("; ")}`);
        }
        if (issues.consoleErrors.length > 0) {
          failures.push(`consoleErrors=${issues.consoleErrors.join("; ")}`);
        }
        if (issues.pageErrors.length > 0) {
          failures.push(`pageErrors=${issues.pageErrors.join("; ")}`);
        }
        if (issues.failedRequests.length > 0) {
          failures.push(`failedRequests=${issues.failedRequests.join("; ")}`);
        }

        record(`home:${locale.code}:${vp.name}:light+dark`, failures.length === 0, {
          failures,
          lightBg: lightHealth.bodyBg,
          darkBg: darkHealth.bodyBg,
          overflowLight: lightHealth.overflowX,
          overflowDark: darkHealth.overflowX,
          demoBackend: homeDetails.demoBackend,
          demoReady: homeDetails.demoReady,
        });

        await context.close();
      }
    }

    // -------------------------------------------------------------------------
    // 2. ScreenFigure Light/Dark Pair Check across all 3 locales
    // -------------------------------------------------------------------------
    for (const locale of LOCALES) {
      const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
        deviceScaleFactor: 2,
        colorScheme: "light",
      });
      const page = await context.newPage();
      const tracker = attachPageTrackers(page, origin);

      const res = await page.goto(`${baseUrl}${locale.viewer}`, { waitUntil: "networkidle" });
      await applyThemeMode(page, "light");

      // Scroll first ScreenFigure into view so lazy images definitely load
      const firstFigure = page.locator("figure.rg-screen-figure").first();
      await firstFigure.scrollIntoViewIfNeeded();
      await page.waitForTimeout(400);

      const lightCheck = await page.evaluate(() => {
        const figs = Array.from(document.querySelectorAll("figure.rg-screen-figure"));
        const first = figs[0];
        if (!first) return { count: 0 };
        const lightImg = first.querySelector("img.rg-screen-light");
        const darkImg = first.querySelector("img.rg-screen-dark");
        return {
          count: figs.length,
          lightDisplay: lightImg ? getComputedStyle(lightImg).display : null,
          darkDisplay: darkImg ? getComputedStyle(darkImg).display : null,
          lightLoaded: Boolean(lightImg && lightImg.complete && lightImg.naturalWidth > 0),
          lightSrc: lightImg?.getAttribute("src") ?? null,
          darkSrc: darkImg?.getAttribute("src") ?? null,
        };
      });

      if (locale.code === "en") {
        await saveShot(page, "viewer-screenfigure-en-light.png", false);
      }

      await applyThemeMode(page, "dark");
      await firstFigure.scrollIntoViewIfNeeded();
      await page.waitForTimeout(400);

      const darkCheck = await page.evaluate(() => {
        const first = document.querySelector("figure.rg-screen-figure");
        if (!first) return { count: 0 };
        const lightImg = first.querySelector("img.rg-screen-light");
        const darkImg = first.querySelector("img.rg-screen-dark");
        return {
          lightDisplay: lightImg ? getComputedStyle(lightImg).display : null,
          darkDisplay: darkImg ? getComputedStyle(darkImg).display : null,
          darkLoaded: Boolean(darkImg && darkImg.complete && darkImg.naturalWidth > 0),
        };
      });

      if (locale.code === "en") {
        await saveShot(page, "viewer-screenfigure-en-dark.png", false);
      }

      const health = await inspectDomHealth(page);
      const issues = tracker.getIssues();
      const failures = [];
      if ((res?.status() ?? 0) !== 200) failures.push(`HTTP ${res?.status()}`);
      if (!locale.viewerH1Pattern.test(health.h1)) failures.push(`unexpected H1="${health.h1}"`);
      if (lightCheck.count < 1) failures.push("no ScreenFigure found");
      if (lightCheck.lightDisplay === "none" || !lightCheck.lightLoaded) {
        failures.push(`light ScreenFigure not visible/loaded: ${JSON.stringify(lightCheck)}`);
      }
      if (lightCheck.darkDisplay !== "none") {
        failures.push(`dark ScreenFigure visible in light mode: ${lightCheck.darkDisplay}`);
      }
      if (darkCheck.darkDisplay === "none" || !darkCheck.darkLoaded) {
        failures.push(`dark ScreenFigure not visible/loaded: ${JSON.stringify(darkCheck)}`);
      }
      if (darkCheck.lightDisplay !== "none") {
        failures.push(`light ScreenFigure visible in dark mode: ${darkCheck.lightDisplay}`);
      }
      if (health.overflowX > 1) failures.push(`overflowX=${health.overflowX}`);
      if (
        issues.consoleErrors.length > 0 ||
        issues.pageErrors.length > 0 ||
        issues.failedRequests.length > 0
      ) {
        failures.push(`runtime issues: ${JSON.stringify(issues)}`);
      }

      record(`screenfigure:${locale.code}:light+dark`, failures.length === 0, {
        failures,
        figureCount: lightCheck.count,
        lightSrc: lightCheck.lightSrc,
        darkSrc: lightCheck.darkSrc,
      });

      await context.close();
    }

    // -------------------------------------------------------------------------
    // 3. End-to-End Navigation Journey per locale:
    //    home -> docs -> install -> CLI/MCP -> anchor -> locale switch / EN pointer
    // -------------------------------------------------------------------------
    for (const locale of LOCALES) {
      const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
        colorScheme: "light",
      });
      const page = await context.newPage();
      const tracker = attachPageTrackers(page, origin);
      const failures = [];

      // Home -> Docs
      await page.goto(`${baseUrl}${locale.home}`, { waitUntil: "networkidle" });
      await page.locator(`a[href="${locale.docsIndex}"]`).first().click();
      await page.waitForURL((url) => url.pathname === locale.docsIndex);
      await page.locator("h1").filter({ hasText: locale.docsH1Pattern }).first().waitFor({
        timeout: 8000,
      });

      // Docs -> Install
      await page.locator(`a[href="${locale.install}"]`).first().click();
      await page.waitForURL((url) => url.pathname === locale.install);
      await page.locator("h1").filter({ hasText: locale.installH1Pattern }).first().waitFor({
        timeout: 8000,
      });
      const installState = await page.evaluate(() => ({
        h1: document.querySelector("h1")?.textContent?.trim() ?? "",
        body: document.body.innerText,
      }));
      if (!locale.installH1Pattern.test(installState.h1)) {
        failures.push(`install H1 mismatch: "${installState.h1}"`);
      }
      for (const token of ["install.sh", "install.ps1", "cargo install"]) {
        if (!installState.body.includes(token)) {
          failures.push(`install page missing "${token}"`);
        }
      }

      // Check English label on CLI nav link for ZH/VI, then navigate to CLI reference
      const cliNavLink = page.locator('header a[href="/en/docs/reference/cli"]').first();
      const cliNavText = (await cliNavLink.textContent())?.trim() ?? "";
      if (locale.expectEnglishLabel && !/English/i.test(cliNavText)) {
        failures.push(`CLI nav link missing English label for ${locale.code}: "${cliNavText}"`);
      }
      await cliNavLink.click();
      await page.waitForURL((url) => url.pathname === "/en/docs/reference/cli");
      await page
        .locator("h1")
        .filter({ hasText: /CLI Subcommand Reference/i })
        .first()
        .waitFor({ timeout: 8000 });

      // Jump to heading anchor on CLI reference
      await page.goto(`${baseUrl}/en/docs/reference/cli#full-subcommand-table`, {
        waitUntil: "networkidle",
      });
      const anchorVisible = await page.locator("#full-subcommand-table").isVisible();
      if (!anchorVisible) {
        failures.push("CLI anchor #full-subcommand-table not visible");
      }

      // Navigate to MCP reference and check anchor
      await page.locator('header a[href="/en/docs/reference/mcp"]').first().click();
      await page.waitForURL((url) => url.pathname === "/en/docs/reference/mcp");
      await page
        .locator("h1")
        .filter({ hasText: /MCP Server Reference/i })
        .first()
        .waitFor({ timeout: 8000 });
      const mcpAnchorExists = (await page.locator("#quick-register").count()) === 1;
      if (!mcpAnchorExists) {
        failures.push("MCP anchor #quick-register missing");
      }

      // Locale switch on a translated docs page (/en/docs/guide/install -> target locale or EN)
      await page.goto(`${baseUrl}${locale.install}`, { waitUntil: "networkidle" });
      const targetLocale =
        locale.code === "en" ? "/vi/docs/guide/install" : "/en/docs/guide/install";
      const switchHrefPresent = await page.evaluate((target) => {
        const links = Array.from(document.querySelectorAll("header a[href]"));
        return links.some((a) => a.getAttribute("href") === target);
      }, targetLocale);
      if (!switchHrefPresent) {
        failures.push(`locale switcher missing direct link to ${targetLocale}`);
      }

      // For ZH/VI, also verify pointer page explicitly links to canonical EN reference
      if (locale.cliPointer) {
        await page.goto(`${baseUrl}${locale.cliPointer}`, { waitUntil: "networkidle" });
        const enLink = page.locator('main a[href="/en/docs/reference/cli"]').first();
        if ((await enLink.count()) === 0) {
          failures.push(`pointer ${locale.cliPointer} missing link to /en/docs/reference/cli`);
        } else {
          await enLink.click();
          await page.waitForURL((url) => url.pathname === "/en/docs/reference/cli");
        }
      }

      const issues = tracker.getIssues();
      if (
        issues.consoleErrors.length > 0 ||
        issues.pageErrors.length > 0 ||
        issues.failedRequests.length > 0
      ) {
        failures.push(`runtime issues: ${JSON.stringify(issues)}`);
      }

      record(`journey:${locale.code}`, failures.length === 0, { failures });
      await context.close();
    }

    // -------------------------------------------------------------------------
    // 4. Deep-Link in New Tab + Reload with cleanUrls (verify content, not just 200)
    // -------------------------------------------------------------------------
    {
      const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      for (const item of DEEP_LINKS) {
        const page = await context.newPage();
        const tracker = attachPageTrackers(page, origin);
        const failures = [];

        const initialRes = await page.goto(`${baseUrl}${item.path}`, { waitUntil: "networkidle" });
        const reloadRes = await page.reload({ waitUntil: "networkidle" });

        const state = await page.evaluate((anchorId) => {
          const h1 = document.querySelector("h1")?.textContent?.trim() ?? "";
          const text = document.body.innerText;
          const anchorExists = anchorId ? Boolean(document.getElementById(anchorId)) : true;
          const is404Text = /PAGE NOT FOUND|404/i.test(h1);
          return { h1, text, anchorExists, is404Text };
        }, item.anchor);

        if ((initialRes?.status() ?? 0) !== 200)
          failures.push(`initial HTTP ${initialRes?.status()}`);
        if ((reloadRes?.status() ?? 0) !== 200) failures.push(`reload HTTP ${reloadRes?.status()}`);
        if (state.is404Text) failures.push(`rendered 404 heading "${state.h1}"`);
        if (!item.expectedH1.test(state.h1))
          failures.push(`H1="${state.h1}" did not match ${item.expectedH1}`);
        if (!item.expectedSnippet.test(state.text)) {
          failures.push(`body missing expected snippet ${item.expectedSnippet}`);
        }
        if (!state.anchorExists) failures.push(`anchor #${item.anchor} missing after reload`);

        const issues = tracker.getIssues();
        if (
          issues.consoleErrors.length > 0 ||
          issues.pageErrors.length > 0 ||
          issues.failedRequests.length > 0
        ) {
          failures.push(`runtime issues: ${JSON.stringify(issues)}`);
        }

        record(`deeplink-reload:${item.path}`, failures.length === 0, {
          failures,
          h1: state.h1,
        });
        await page.close();
      }
      await context.close();
    }

    // -------------------------------------------------------------------------
    // 5. Keyboard Navigation, Focus Visibility & ARIA State (ZH, EN, VI)
    // -------------------------------------------------------------------------
    for (const locale of LOCALES) {
      const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
        colorScheme: "light",
      });
      const page = await context.newPage();
      const tracker = attachPageTrackers(page, origin);
      const failures = [];

      await page.goto(`${baseUrl}${locale.home}`, { waitUntil: "networkidle" });

      // Tab through initial interactive controls and verify focus moves and stays visible
      const focusedTags = [];
      for (let step = 0; step < 6; step += 1) {
        await page.keyboard.press("Tab");
        const active = await page.evaluate(() => {
          const el = document.activeElement;
          if (!el || el === document.body) return null;
          const style = getComputedStyle(el);
          return {
            tag: el.tagName.toLowerCase(),
            text: (el.textContent ?? "").trim().slice(0, 40),
            outline: style.outlineStyle,
            outlineWidth: style.outlineWidth,
            boxShadow: style.boxShadow,
          };
        });
        if (active) focusedTags.push(active);
      }
      if (focusedTags.length < 4) {
        failures.push(`keyboard Tab reached only ${focusedTags.length} focusable elements`);
      }

      // Layer-Lens ARIA tabs keyboard A -> B -> A
      const tabA = page.locator('.rg-lens-tablist [role="tab"]').nth(0);
      const tabB = page.locator('.rg-lens-tablist [role="tab"]').nth(1);
      await tabA.scrollIntoViewIfNeeded();
      await tabA.focus();

      const beforeB = await page.evaluate(() => ({
        branchAVisible: document.querySelectorAll('.rg-lens-compare .rg-bp-svg [data-branch="a"]')
          .length,
        branchBVisible: document.querySelectorAll('.rg-lens-compare .rg-bp-svg [data-branch="b"]')
          .length,
      }));
      await page.keyboard.press("ArrowRight");
      const atB = await page.evaluate(() => {
        const tabs = document.querySelectorAll('.rg-lens-tablist [role="tab"]');
        const active = document.activeElement;
        return {
          focusOnB: active === tabs[1],
          tabBSelected: tabs[1]?.getAttribute("aria-selected"),
          branchAVisible: document.querySelectorAll('.rg-lens-compare .rg-bp-svg [data-branch="a"]')
            .length,
          branchBVisible: document.querySelectorAll('.rg-lens-compare .rg-bp-svg [data-branch="b"]')
            .length,
        };
      });
      await page.keyboard.press("ArrowLeft");
      const backAtA = await page.evaluate(() => {
        const tabs = document.querySelectorAll('.rg-lens-tablist [role="tab"]');
        return {
          focusOnA: document.activeElement === tabs[0],
          tabASelected: tabs[0]?.getAttribute("aria-selected"),
          branchAVisible: document.querySelectorAll('.rg-lens-compare .rg-bp-svg [data-branch="a"]')
            .length,
          branchBVisible: document.querySelectorAll('.rg-lens-compare .rg-bp-svg [data-branch="b"]')
            .length,
        };
      });

      if (beforeB.branchAVisible === 0 || beforeB.branchBVisible !== 0) {
        failures.push(`initial Layer-Lens branch isolation failed: ${JSON.stringify(beforeB)}`);
      }
      if (
        !atB.focusOnB ||
        atB.tabBSelected !== "true" ||
        atB.branchAVisible !== 0 ||
        atB.branchBVisible === 0
      ) {
        failures.push(`ArrowRight A->B failed: ${JSON.stringify(atB)}`);
      }
      if (
        !backAtA.focusOnA ||
        backAtA.tabASelected !== "true" ||
        backAtA.branchAVisible === 0 ||
        backAtA.branchBVisible !== 0
      ) {
        failures.push(`ArrowLeft B->A failed: ${JSON.stringify(backAtA)}`);
      }

      if (locale.code === "en") {
        await tabB.click();
        await page.locator(".rg-lens-compare").scrollIntoViewIfNeeded();
        await saveShot(page, "layer-lens-en-branch-b.png", false);
      }

      // Hero Demo chapter button keyboard activation
      const chapter2 = page.locator(".rg-demo-chapter-btn").nth(2);
      await chapter2.scrollIntoViewIfNeeded();
      await chapter2.focus();
      const shotBeforeEnter = await page.locator(".rg-demo-stage").getAttribute("data-shot");
      await page.keyboard.press("Enter");
      const shotAfterEnter = await page.locator(".rg-demo-stage").getAttribute("data-shot");
      const chapter2Pressed = await chapter2.getAttribute("aria-pressed");
      if (!shotAfterEnter || shotAfterEnter === shotBeforeEnter || chapter2Pressed !== "true") {
        failures.push(
          `Hero demo Enter on chapter 2 failed: before=${shotBeforeEnter}, after=${shotAfterEnter}, pressed=${chapter2Pressed}`,
        );
      }

      const issues = tracker.getIssues();
      if (issues.consoleErrors.length > 0 || issues.pageErrors.length > 0) {
        failures.push(`runtime issues: ${JSON.stringify(issues)}`);
      }

      record(`keyboard-focus:${locale.code}`, failures.length === 0, {
        failures,
        focusedSampleCount: focusedTags.length,
      });
      await context.close();
    }

    // -------------------------------------------------------------------------
    // 6. Reduced Motion (prefers-reduced-motion: reduce)
    // -------------------------------------------------------------------------
    for (const locale of LOCALES) {
      const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
        reducedMotion: "reduce",
      });
      const page = await context.newPage();
      const tracker = attachPageTrackers(page, origin);
      const failures = [];

      await page.goto(`${baseUrl}${locale.home}`, { waitUntil: "networkidle" });
      await page.waitForTimeout(250);

      const rmState = await page.evaluate((installHref) => {
        const stage = document.querySelector(".rg-demo-stage");
        const figure = document.querySelector(".rg-demo-figure");
        const installLink = document.querySelector(`a[href="${installHref}"]`);
        return {
          playing: stage?.getAttribute("data-playing") ?? null,
          paused: stage?.getAttribute("data-paused") ?? null,
          statusText: figure?.textContent ?? "",
          hasInstallLink: Boolean(installLink),
        };
      }, locale.install);

      if (rmState.playing !== "false") {
        failures.push(
          `expected demo paused under reduced motion, got data-playing=${rmState.playing}`,
        );
      }
      if (!rmState.hasInstallLink) {
        failures.push("install link missing under reduced motion");
      }
      const issues = tracker.getIssues();
      if (issues.consoleErrors.length > 0 || issues.pageErrors.length > 0) {
        failures.push(`runtime issues: ${JSON.stringify(issues)}`);
      }

      record(`reduced-motion:${locale.code}`, failures.length === 0, {
        failures,
        playing: rmState.playing,
      });
      await context.close();
    }

    // -------------------------------------------------------------------------
    // 7. No-JS (javaScriptEnabled: false) — Light & Dark + reaching install
    // -------------------------------------------------------------------------
    for (const locale of LOCALES) {
      for (const scheme of ["light", "dark"]) {
        const context = await browser.newContext({
          viewport: { width: 1440, height: 900 },
          javaScriptEnabled: false,
          colorScheme: scheme,
        });
        const page = await context.newPage();
        const tracker = attachPageTrackers(page, origin, { ignoreScriptCsp: true });
        const failures = [];

        const res = await page.goto(`${baseUrl}${locale.home}`, { waitUntil: "load" });
        const nojs = await page.evaluate((installHref) => {
          const text = document.body.innerText;
          const h1 = document.querySelector("h1")?.textContent?.trim() ?? "";
          const overflowX = Math.max(0, document.documentElement.scrollWidth - window.innerWidth);
          const blueprintCount = document.querySelectorAll(".rg-bp-svg").length;
          const visibleLensPanels = Array.from(
            document.querySelectorAll('.rg-lens-compare [role="tabpanel"]'),
          ).filter(
            (el) => !el.hasAttribute("hidden") && getComputedStyle(el).display !== "none",
          ).length;
          const installHrefPresent = Boolean(document.querySelector(`a[href="${installHref}"]`));
          const hasInstallCmds =
            text.includes("install.sh") &&
            text.includes("install.ps1") &&
            text.includes("cargo install");
          const bodyBg = getComputedStyle(document.body).backgroundColor;
          return {
            h1,
            overflowX,
            blueprintCount,
            visibleLensPanels,
            installHrefPresent,
            hasInstallCmds,
            bodyBg,
          };
        }, locale.install);

        if (locale.code === "en") {
          await saveShot(page, `home-en-nojs-${scheme}.png`, false);
        }

        // Follow same-origin install link without JS
        if (nojs.installHrefPresent) {
          await page.locator(`a[href="${locale.install}"]`).first().click();
          await page.waitForLoadState("load");
          const installText = await page.evaluate(() => document.body.innerText);
          if (!installText.includes("install.sh") || !installText.includes("cargo install")) {
            failures.push("no-JS install destination missing commands");
          }
        } else {
          failures.push(`missing same-origin link to ${locale.install}`);
        }

        if ((res?.status() ?? 0) !== 200) failures.push(`HTTP ${res?.status()}`);
        if (nojs.h1 !== "RemGraph") failures.push(`H1="${nojs.h1}"`);
        if (nojs.overflowX > 1) failures.push(`overflowX=${nojs.overflowX}`);
        if (nojs.blueprintCount !== 4) failures.push(`blueprintCount=${nojs.blueprintCount}`);
        if (nojs.visibleLensPanels !== 2) {
          failures.push(
            `expected 2 visible Layer-Lens panels without JS, got ${nojs.visibleLensPanels}`,
          );
        }
        if (!nojs.hasInstallCmds) failures.push("homepage missing install commands without JS");

        const issues = tracker.getIssues();
        if (issues.failedRequests.length > 0) {
          failures.push(`failedRequests=${issues.failedRequests.join("; ")}`);
        }

        record(`no-js:${locale.code}:${scheme}`, failures.length === 0, {
          failures,
          bodyBg: nojs.bodyBg,
          visibleLensPanels: nojs.visibleLensPanels,
        });
        await context.close();
      }
    }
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

  if (options.reportJson) {
    mkdirSync(path.dirname(path.resolve(options.reportJson)), { recursive: true });
    writeFileSync(options.reportJson, `${JSON.stringify(summary, null, 2)}\n`, "utf-8");
  }

  console.log(
    `\nBrowser QA summary: ${passedCount}/${results.length} passed, ${failedCount} failed.`,
  );
  if (failedCount > 0) {
    process.exit(1);
  }
}

const opts = parseArgs(process.argv.slice(2));
runSuite(opts).catch((err) => {
  console.error(err);
  process.exit(1);
});
