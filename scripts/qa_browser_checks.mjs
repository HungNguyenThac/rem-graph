import path from "node:path";

export const LOCALES = Object.freeze([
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
    switchTarget: { href: "/en/docs/guide/install", lang: "en", h1Pattern: /Install/i },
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
    switchTarget: { href: "/vi/docs/guide/install", lang: "vi", h1Pattern: /Cài đặt/i },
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
    switchTarget: { href: "/en/docs/guide/install", lang: "en", h1Pattern: /Install/i },
  },
]);

export const VIEWPORTS = Object.freeze([
  { name: "desktop", width: 1440, height: 900 },
  { name: "mobile", width: 390, height: 844 },
]);

export const DEEP_LINKS = Object.freeze([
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

export function rgbLuminance(rgbString) {
  const match = rgbString.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/i);
  if (!match) return null;
  const [r, g, b] = [Number(match[1]), Number(match[2]), Number(match[3])];
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
}

export function attachPageTrackers(page, origin, options = {}) {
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
  };
}

function appendRuntimeFailures(tracker, failures, options = {}) {
  const { checkConsole = true, checkPageErrors = true, checkRequests = true } = options;
  const issues = tracker.getIssues();
  if (checkConsole && issues.consoleErrors.length > 0) {
    failures.push(`consoleErrors=${issues.consoleErrors.join("; ")}`);
  }
  if (checkPageErrors && issues.pageErrors.length > 0) {
    failures.push(`pageErrors=${issues.pageErrors.join("; ")}`);
  }
  if (checkRequests && issues.failedRequests.length > 0) {
    failures.push(`failedRequests=${issues.failedRequests.join("; ")}`);
  }
}

function appendDomHealthFailures(health, failures, label) {
  if (health.overflowX > 1) {
    failures.push(`${label} overflowX=${health.overflowX}`);
  }
  if (health.brokenImages.length > 0) {
    failures.push(`${label} brokenImages=${health.brokenImages.join(", ")}`);
  }
  if (health.a11yViolations.length > 0) {
    failures.push(`${label} a11y=${health.a11yViolations.join("; ")}`);
  }
}

export async function waitForVisibleImages(page, { timeout = 15000 } = {}) {
  await page.evaluate(async () => {
    const imgs = Array.from(document.querySelectorAll("img"));
    for (const img of imgs) {
      const style = getComputedStyle(img);
      if (style.display === "none" || style.visibility === "hidden") continue;
      if (img.closest("[hidden]")) continue;
      if (img.loading === "lazy") {
        img.loading = "eager";
      }
      if (!img.complete) {
        img.scrollIntoView({ block: "nearest" });
      }
    }
  });
  await page
    .waitForFunction(
      () => {
        for (const img of document.querySelectorAll("img")) {
          const style = getComputedStyle(img);
          if (style.display === "none" || style.visibility === "hidden") continue;
          if (img.closest("[hidden]")) continue;
          if (!img.complete || img.naturalWidth === 0) return false;
        }
        return true;
      },
      undefined,
      { timeout },
    )
    .catch(() => {});
  await page.evaluate(() => window.scrollTo(0, 0));
}

export async function applyThemeMode(page, mode) {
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
  await waitForVisibleImages(page);
}

export async function inspectDomHealth(page) {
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

async function runIsolatedCheck(ctx, name, contextOptions, trackerOptions, fn) {
  const context = await ctx.browser.newContext(contextOptions);
  const failures = [];
  let details = {};
  try {
    const page = await context.newPage();
    const tracker = attachPageTrackers(page, ctx.origin, trackerOptions);
    details = (await fn({ page, context, tracker, failures })) ?? {};
  } catch (err) {
    failures.push(`uncaught error: ${err instanceof Error ? err.message : String(err)}`);
  } finally {
    await context.close();
  }
  ctx.record(name, failures.length === 0, { failures, ...details });
}

export async function saveScreenshot(ctx, page, filename, fullPage = false) {
  if (!ctx.screenshotsDir) return;
  const outPath = path.join(ctx.screenshotsDir, filename);
  await page.screenshot({ path: outPath, fullPage });
  ctx.screenshots.push(filename);
}

// -----------------------------------------------------------------------------
// 1. Homepage Matrix: 3 locales x 2 viewports x light/dark
// -----------------------------------------------------------------------------
export async function checkHomeMatrix(ctx) {
  for (const locale of LOCALES) {
    for (const vp of VIEWPORTS) {
      await runIsolatedCheck(
        ctx,
        `home:${locale.code}:${vp.name}:light+dark`,
        {
          viewport: { width: vp.width, height: vp.height },
          deviceScaleFactor: 2,
          colorScheme: "light",
        },
        {},
        async ({ page, tracker, failures }) => {
          const res = await page.goto(`${ctx.baseUrl}${locale.home}`, { waitUntil: "networkidle" });
          await page.evaluate(() => document.fonts.ready);
          await page.waitForTimeout(300);

          await applyThemeMode(page, "light");
          // Wait briefly for Web Worker / fallback canvas initialization
          await page
            .waitForFunction(
              () =>
                document.querySelector("canvas.rg-demo-canvas")?.getAttribute("data-ready") ===
                "true",
              { timeout: 5000 },
            )
            .catch(() => {});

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
            await saveScreenshot(ctx, page, `home-${locale.code}-${vp.name}-light.png`, false);
          }

          await applyThemeMode(page, "dark");
          const darkHealth = await inspectDomHealth(page);
          const darkLum = rgbLuminance(darkHealth.bodyBg);
          if (locale.code === "en" || (vp.name === "desktop" && locale.code === "vi")) {
            await saveScreenshot(ctx, page, `home-${locale.code}-${vp.name}-dark.png`, false);
          }

          if ((res?.status() ?? 0) !== 200) failures.push(`HTTP ${res?.status()}`);
          if (lightHealth.lang !== locale.lang) {
            failures.push(`lang=${lightHealth.lang}, expected ${locale.lang}`);
          }
          if (lightHealth.h1 !== "RemGraph") failures.push(`H1="${lightHealth.h1}"`);
          if (!homeDetails.hasInstallCmds) failures.push("missing install commands");
          if (homeDetails.installGuideLinks === 0) failures.push("missing install guide link");
          if (homeDetails.blueprintCount !== 4) {
            failures.push(`blueprintCount=${homeDetails.blueprintCount}`);
          }
          if (!homeDetails.hasCanvas || homeDetails.chapterButtons !== 6) {
            failures.push(`demo canvas/chapters invalid: ${JSON.stringify(homeDetails)}`);
          }
          if (homeDetails.demoReady !== "true") {
            failures.push(`demo canvas not ready: data-ready=${homeDetails.demoReady}`);
          }
          if (homeDetails.demoBackend !== "worker" && homeDetails.demoBackend !== "main") {
            failures.push(`demo backend did not activate: data-backend=${homeDetails.demoBackend}`);
          }
          if (lightLum === null || darkLum === null || lightLum <= darkLum) {
            failures.push(
              `theme background did not switch light->dark (light=${lightHealth.bodyBg}, dark=${darkHealth.bodyBg})`,
            );
          }
          appendDomHealthFailures(lightHealth, failures, "light");
          appendDomHealthFailures(darkHealth, failures, "dark");
          appendRuntimeFailures(tracker, failures);

          return {
            lightBg: lightHealth.bodyBg,
            darkBg: darkHealth.bodyBg,
            overflowLight: lightHealth.overflowX,
            overflowDark: darkHealth.overflowX,
            demoBackend: homeDetails.demoBackend,
            demoReady: homeDetails.demoReady,
          };
        },
      );
    }
  }
}

// -----------------------------------------------------------------------------
// 2. ScreenFigure Light/Dark Pair Check across all 3 locales (every figure)
// -----------------------------------------------------------------------------
export async function checkScreenFigures(ctx) {
  for (const locale of LOCALES) {
    await runIsolatedCheck(
      ctx,
      `screenfigure:${locale.code}:light+dark`,
      {
        viewport: { width: 1440, height: 900 },
        deviceScaleFactor: 2,
        colorScheme: "light",
      },
      {},
      async ({ page, tracker, failures }) => {
        const res = await page.goto(`${ctx.baseUrl}${locale.viewer}`, { waitUntil: "networkidle" });
        const figures = page.locator("figure.rg-screen-figure");
        const count = await figures.count();

        async function inspectAllFiguresInMode(mode) {
          await applyThemeMode(page, mode);
          for (let i = 0; i < count; i += 1) {
            await figures.nth(i).scrollIntoViewIfNeeded();
          }
          await page.waitForTimeout(350);
          const health = await inspectDomHealth(page);
          const states = await page.evaluate(() =>
            Array.from(document.querySelectorAll("figure.rg-screen-figure")).map((fig, idx) => {
              const lightImg = fig.querySelector("img.rg-screen-light");
              const darkImg = fig.querySelector("img.rg-screen-dark");
              return {
                index: idx,
                lightDisplay: lightImg ? getComputedStyle(lightImg).display : null,
                darkDisplay: darkImg ? getComputedStyle(darkImg).display : null,
                lightLoaded: Boolean(lightImg && lightImg.complete && lightImg.naturalWidth > 0),
                darkLoaded: Boolean(darkImg && darkImg.complete && darkImg.naturalWidth > 0),
                lightSrc: lightImg?.getAttribute("src") ?? null,
                darkSrc: darkImg?.getAttribute("src") ?? null,
              };
            }),
          );
          return { health, states };
        }

        const light = await inspectAllFiguresInMode("light");
        if (locale.code === "en" && count > 0) {
          await figures.first().scrollIntoViewIfNeeded();
          await saveScreenshot(ctx, page, "viewer-screenfigure-en-light.png", false);
        }

        const dark = await inspectAllFiguresInMode("dark");
        if (locale.code === "en" && count > 0) {
          await figures.first().scrollIntoViewIfNeeded();
          await saveScreenshot(ctx, page, "viewer-screenfigure-en-dark.png", false);
        }

        if ((res?.status() ?? 0) !== 200) failures.push(`HTTP ${res?.status()}`);
        if (!locale.viewerH1Pattern.test(light.health.h1)) {
          failures.push(`unexpected H1="${light.health.h1}"`);
        }
        if (count < 1) failures.push("no ScreenFigure found");

        for (const fig of light.states) {
          if (fig.lightDisplay === "none" || !fig.lightLoaded) {
            failures.push(`figure[${fig.index}] light image not visible/loaded: ${fig.lightSrc}`);
          }
          if (fig.darkDisplay !== "none") {
            failures.push(`figure[${fig.index}] dark image visible in light mode`);
          }
        }
        for (const fig of dark.states) {
          if (fig.darkDisplay === "none" || !fig.darkLoaded) {
            failures.push(`figure[${fig.index}] dark image not visible/loaded: ${fig.darkSrc}`);
          }
          if (fig.lightDisplay !== "none") {
            failures.push(`figure[${fig.index}] light image visible in dark mode`);
          }
        }

        appendDomHealthFailures(light.health, failures, "light");
        appendDomHealthFailures(dark.health, failures, "dark");
        appendRuntimeFailures(tracker, failures);

        return {
          figureCount: count,
          lightSrc: light.states[0]?.lightSrc ?? null,
          darkSrc: light.states[0]?.darkSrc ?? null,
        };
      },
    );
  }
}

// -----------------------------------------------------------------------------
// 3. End-to-End Navigation Journey per locale:
//    home -> docs -> install -> CLI/MCP -> anchor -> locale switch / EN pointer
// -----------------------------------------------------------------------------
export async function checkJourneys(ctx) {
  for (const locale of LOCALES) {
    await runIsolatedCheck(
      ctx,
      `journey:${locale.code}`,
      { viewport: { width: 1440, height: 900 }, colorScheme: "light" },
      {},
      async ({ page, tracker, failures }) => {
        // Home -> Docs
        await page.goto(`${ctx.baseUrl}${locale.home}`, { waitUntil: "networkidle" });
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
        await page.goto(`${ctx.baseUrl}/en/docs/reference/cli#full-subcommand-table`, {
          waitUntil: "networkidle",
        });
        if (!(await page.locator("#full-subcommand-table").isVisible())) {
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
        if ((await page.locator("#quick-register").count()) !== 1) {
          failures.push("MCP anchor #quick-register missing");
        }

        // Locale switch on a translated docs page: verify header link AND actually navigate to target locale
        await page.goto(`${ctx.baseUrl}${locale.install}`, { waitUntil: "networkidle" });
        const { href: targetHref, lang: targetLang, h1Pattern: targetH1 } = locale.switchTarget;
        const switchHref = await page.evaluate((target) => {
          const link = Array.from(document.querySelectorAll("header a[href]")).find(
            (a) => a.getAttribute("href") === target,
          );
          return link ? link.getAttribute("href") : null;
        }, targetHref);
        if (!switchHref) {
          failures.push(`locale switcher missing direct link to ${targetHref}`);
        } else {
          const switchRes = await page.goto(`${ctx.baseUrl}${switchHref}`, {
            waitUntil: "networkidle",
          });
          const switched = await page.evaluate(() => ({
            lang: document.documentElement.lang,
            h1: document.querySelector("h1")?.textContent?.trim() ?? "",
          }));
          if ((switchRes?.status() ?? 0) !== 200) {
            failures.push(`locale switch destination HTTP ${switchRes?.status()}`);
          }
          if (switched.lang !== targetLang) {
            failures.push(`locale switch lang=${switched.lang}, expected ${targetLang}`);
          }
          if (!targetH1.test(switched.h1)) {
            failures.push(`locale switch H1="${switched.h1}" did not match ${targetH1}`);
          }
        }

        // For ZH/VI, also verify pointer page explicitly links to canonical EN reference
        if (locale.cliPointer) {
          await page.goto(`${ctx.baseUrl}${locale.cliPointer}`, { waitUntil: "networkidle" });
          const enLink = page.locator('main a[href="/en/docs/reference/cli"]').first();
          if ((await enLink.count()) === 0) {
            failures.push(`pointer ${locale.cliPointer} missing link to /en/docs/reference/cli`);
          } else {
            await enLink.click();
            await page.waitForURL((url) => url.pathname === "/en/docs/reference/cli");
          }
        }

        appendRuntimeFailures(tracker, failures);
      },
    );
  }
}

// -----------------------------------------------------------------------------
// 4. Deep-Link in New Tab + Reload with cleanUrls (verify content, not just 200)
// -----------------------------------------------------------------------------
export async function checkDeepLinks(ctx) {
  for (const item of DEEP_LINKS) {
    await runIsolatedCheck(
      ctx,
      `deeplink-reload:${item.path}`,
      { viewport: { width: 1440, height: 900 } },
      {},
      async ({ page, tracker, failures }) => {
        const initialRes = await page.goto(`${ctx.baseUrl}${item.path}`, {
          waitUntil: "networkidle",
        });
        const reloadRes = await page.reload({ waitUntil: "networkidle" });

        const state = await page.evaluate((anchorId) => {
          const h1 = document.querySelector("h1")?.textContent?.trim() ?? "";
          const text = document.body.innerText;
          const anchorExists = anchorId ? Boolean(document.getElementById(anchorId)) : true;
          const is404Text = /PAGE NOT FOUND|404/i.test(h1);
          return { h1, text, anchorExists, is404Text };
        }, item.anchor);

        if ((initialRes?.status() ?? 0) !== 200) {
          failures.push(`initial HTTP ${initialRes?.status()}`);
        }
        if ((reloadRes?.status() ?? 0) !== 200) {
          failures.push(`reload HTTP ${reloadRes?.status()}`);
        }
        if (state.is404Text) failures.push(`rendered 404 heading "${state.h1}"`);
        if (!item.expectedH1.test(state.h1)) {
          failures.push(`H1="${state.h1}" did not match ${item.expectedH1}`);
        }
        if (!item.expectedSnippet.test(state.text)) {
          failures.push(`body missing expected snippet ${item.expectedSnippet}`);
        }
        if (!state.anchorExists) failures.push(`anchor #${item.anchor} missing after reload`);

        appendRuntimeFailures(tracker, failures);
        return { h1: state.h1 };
      },
    );
  }
}

// -----------------------------------------------------------------------------
// 5. Keyboard Navigation, Focus Visibility & ARIA State (ZH, EN, VI)
// -----------------------------------------------------------------------------
export async function checkKeyboardAndAria(ctx) {
  for (const locale of LOCALES) {
    await runIsolatedCheck(
      ctx,
      `keyboard-focus:${locale.code}`,
      { viewport: { width: 1440, height: 900 }, colorScheme: "light" },
      {},
      async ({ page, tracker, failures }) => {
        await page.goto(`${ctx.baseUrl}${locale.home}`, { waitUntil: "networkidle" });

        // Tab through initial interactive controls: verify distinct focusable targets AND visible focus indicator
        const focusedKeys = new Set();
        let visibleFocusCount = 0;
        for (let step = 0; step < 6; step += 1) {
          await page.keyboard.press("Tab");
          const active = await page.evaluate(() => {
            const el = document.activeElement;
            if (!el || el === document.body) return null;
            const style = getComputedStyle(el);
            const outlineWidth = Number.parseFloat(style.outlineWidth) || 0;
            const hasOutline = style.outlineStyle !== "none" && outlineWidth > 0;
            const hasShadow = style.boxShadow !== "none" && style.boxShadow !== "";
            const key = `${el.tagName}:${el.id}:${el.getAttribute("href") ?? ""}:${(el.textContent ?? "").trim().slice(0, 30)}`;
            return { key, hasVisibleIndicator: hasOutline || hasShadow };
          });
          if (active) {
            focusedKeys.add(active.key);
            if (active.hasVisibleIndicator) visibleFocusCount += 1;
          }
        }
        if (focusedKeys.size < 4) {
          failures.push(
            `keyboard Tab reached only ${focusedKeys.size} distinct focusable elements (possible focus trap)`,
          );
        }
        if (visibleFocusCount === 0) {
          failures.push("none of the Tab-focused elements exposed a visible outline or box-shadow");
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
          return {
            focusOnB: document.activeElement === tabs[1],
            tabBSelected: tabs[1]?.getAttribute("aria-selected"),
            branchAVisible: document.querySelectorAll(
              '.rg-lens-compare .rg-bp-svg [data-branch="a"]',
            ).length,
            branchBVisible: document.querySelectorAll(
              '.rg-lens-compare .rg-bp-svg [data-branch="b"]',
            ).length,
          };
        });
        await page.keyboard.press("ArrowLeft");
        const backAtA = await page.evaluate(() => {
          const tabs = document.querySelectorAll('.rg-lens-tablist [role="tab"]');
          return {
            focusOnA: document.activeElement === tabs[0],
            tabASelected: tabs[0]?.getAttribute("aria-selected"),
            branchAVisible: document.querySelectorAll(
              '.rg-lens-compare .rg-bp-svg [data-branch="a"]',
            ).length,
            branchBVisible: document.querySelectorAll(
              '.rg-lens-compare .rg-bp-svg [data-branch="b"]',
            ).length,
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
          await saveScreenshot(ctx, page, "layer-lens-en-branch-b.png", false);
        }

        // Hero Demo chapter button keyboard activation: pause first & resolve a stable index for an inactive chapter
        const playBtn = page.locator(".rg-demo-play-btn").first();
        await playBtn.scrollIntoViewIfNeeded();
        if ((await playBtn.getAttribute("data-state")) === "playing") {
          await playBtn.click();
        }
        const targetIndex = await page.evaluate(() => {
          const buttons = Array.from(document.querySelectorAll(".rg-demo-chapter-btn"));
          return buttons.findIndex((btn) => btn.getAttribute("aria-pressed") === "false");
        });
        if (targetIndex < 0) {
          failures.push("Hero demo had no inactive chapter button to activate");
        } else {
          const targetChapter = page.locator(".rg-demo-chapter-btn").nth(targetIndex);
          await targetChapter.focus();
          const shotBeforeEnter = await page.locator(".rg-demo-stage").getAttribute("data-shot");
          await page.keyboard.press("Enter");
          const shotAfterEnter = await page.locator(".rg-demo-stage").getAttribute("data-shot");
          const chapterPressed = await targetChapter.getAttribute("aria-pressed");
          if (!shotAfterEnter || shotAfterEnter === shotBeforeEnter || chapterPressed !== "true") {
            failures.push(
              `Hero demo Enter on chapter ${targetIndex} failed: before=${shotBeforeEnter}, after=${shotAfterEnter}, pressed=${chapterPressed}`,
            );
          }
        }

        appendRuntimeFailures(tracker, failures);
        return {
          distinctFocusedCount: focusedKeys.size,
          visibleFocusCount,
        };
      },
    );
  }
}

// -----------------------------------------------------------------------------
// 6. Reduced Motion (prefers-reduced-motion: reduce)
// -----------------------------------------------------------------------------
export async function checkReducedMotion(ctx) {
  for (const locale of LOCALES) {
    await runIsolatedCheck(
      ctx,
      `reduced-motion:${locale.code}`,
      { viewport: { width: 1440, height: 900 }, reducedMotion: "reduce" },
      {},
      async ({ page, tracker, failures }) => {
        await page.goto(`${ctx.baseUrl}${locale.home}`, { waitUntil: "networkidle" });
        await page.waitForTimeout(250);

        const rmState = await page.evaluate((installHref) => {
          const stage = document.querySelector(".rg-demo-stage");
          const installLink = document.querySelector(`a[href="${installHref}"]`);
          return {
            playing: stage?.getAttribute("data-playing") ?? null,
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
        appendRuntimeFailures(tracker, failures);
        return { playing: rmState.playing };
      },
    );
  }
}

// -----------------------------------------------------------------------------
// 7. No-JS (javaScriptEnabled: false) — Light & Dark + poster + reaching install
// -----------------------------------------------------------------------------
export async function checkNoJs(ctx) {
  for (const locale of LOCALES) {
    let lightBodyBg = null;
    for (const scheme of ["light", "dark"]) {
      await runIsolatedCheck(
        ctx,
        `no-js:${locale.code}:${scheme}`,
        {
          viewport: { width: 1440, height: 900 },
          javaScriptEnabled: false,
          colorScheme: scheme,
        },
        { ignoreScriptCsp: true },
        async ({ page, tracker, failures }) => {
          const res = await page.goto(`${ctx.baseUrl}${locale.home}`, { waitUntil: "load" });
          const nojs = await page.evaluate(
            ({ installHref, targetScheme }) => {
              const text = document.body.innerText;
              const h1 = document.querySelector("h1")?.textContent?.trim() ?? "";
              const overflowX = Math.max(
                0,
                document.documentElement.scrollWidth - window.innerWidth,
              );
              const blueprintCount = document.querySelectorAll(".rg-bp-svg").length;
              const visibleLensPanels = Array.from(
                document.querySelectorAll('.rg-lens-compare [role="tabpanel"]'),
              ).filter(
                (el) => !el.hasAttribute("hidden") && getComputedStyle(el).display !== "none",
              ).length;
              const installHrefPresent = Boolean(
                document.querySelector(`a[href="${installHref}"]`),
              );
              const hasInstallCmds =
                text.includes("install.sh") &&
                text.includes("install.ps1") &&
                text.includes("cargo install");
              const bodyBg = getComputedStyle(document.body).backgroundColor;
              const expectedPoster = document.querySelector(
                targetScheme === "dark" ? "img.rg-demo-poster-dark" : "img.rg-demo-poster-light",
              );
              const posterVisible = Boolean(
                expectedPoster && getComputedStyle(expectedPoster).display !== "none",
              );
              const posterLoaded = Boolean(
                expectedPoster && expectedPoster.complete && expectedPoster.naturalWidth > 0,
              );
              return {
                h1,
                overflowX,
                blueprintCount,
                visibleLensPanels,
                installHrefPresent,
                hasInstallCmds,
                bodyBg,
                posterVisible,
                posterLoaded,
              };
            },
            { installHref: locale.install, targetScheme: scheme },
          );

          if (scheme === "light") {
            lightBodyBg = nojs.bodyBg;
          } else {
            const lightLum = lightBodyBg ? rgbLuminance(lightBodyBg) : null;
            const darkLum = rgbLuminance(nojs.bodyBg);
            if (lightLum === null || darkLum === null || darkLum >= lightLum) {
              failures.push(
                `no-JS dark mode did not darken background (light=${lightBodyBg}, dark=${nojs.bodyBg})`,
              );
            }
          }

          if (!nojs.posterVisible || !nojs.posterLoaded) {
            failures.push(
              `no-JS ${scheme} poster not visible/loaded (visible=${nojs.posterVisible}, loaded=${nojs.posterLoaded})`,
            );
          }

          if (locale.code === "en") {
            await saveScreenshot(ctx, page, `home-en-nojs-${scheme}.png`, false);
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

          // In no-JS mode JS cannot run pageerror, but console errors & failed requests still matter.
          appendRuntimeFailures(tracker, failures, {
            checkConsole: true,
            checkPageErrors: false,
            checkRequests: true,
          });

          return {
            bodyBg: nojs.bodyBg,
            visibleLensPanels: nojs.visibleLensPanels,
            posterLoaded: nojs.posterLoaded,
          };
        },
      );
    }
  }
}
