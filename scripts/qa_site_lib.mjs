import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { gzipSync } from "node:zlib";

export const PERFORMANCE_BUDGETS = Object.freeze({
  lcpMs: 2500,
  cls: 0.1,
});

const MIME_TYPES = Object.freeze({
  ".css": "text/css; charset=utf-8",
  ".html": "text/html; charset=utf-8",
  ".ico": "image/x-icon",
  ".jpeg": "image/jpeg",
  ".jpg": "image/jpeg",
  ".js": "application/javascript; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".mjs": "application/javascript; charset=utf-8",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".txt": "text/plain; charset=utf-8",
  ".webp": "image/webp",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
  ".xml": "application/xml; charset=utf-8",
});

const COMPRESSIBLE_EXTENSIONS = new Set([
  ".css",
  ".html",
  ".js",
  ".json",
  ".mjs",
  ".svg",
  ".txt",
  ".xml",
]);

function acceptsGzip(req) {
  const header = req.headers?.["accept-encoding"];
  if (typeof header !== "string") return false;
  return /\bgzip\b/i.test(header);
}

function isInsideRoot(rootDir, candidatePath) {
  const rel = path.relative(rootDir, candidatePath);
  return rel === "" || (!rel.startsWith("..") && !path.isAbsolute(rel));
}

function isRegularFile(filePath) {
  try {
    return statSync(filePath).isFile();
  } catch {
    return false;
  }
}

export function resolveCleanUrlPath(distDir, rawPathname) {
  const rootDir = path.resolve(distDir);
  if (typeof rawPathname !== "string" || rawPathname.includes("\0")) {
    return { status: 400, filePath: null, redirect: null };
  }

  let decoded;
  try {
    decoded = decodeURIComponent(rawPathname);
  } catch {
    return { status: 400, filePath: null, redirect: null };
  }

  if (decoded.includes("\0") || decoded.includes("\\")) {
    return { status: 400, filePath: null, redirect: null };
  }

  const segments = decoded.split("/");
  if (segments.some((segment) => segment === "..")) {
    return { status: 400, filePath: null, redirect: null };
  }

  const normalized = decoded.startsWith("/") ? decoded : `/${decoded}`;
  const trimmed = normalized.replace(/^\/+/, "");

  // 1. Directory index request (e.g. "/" or "/en/docs/")
  if (normalized.endsWith("/")) {
    const indexFile = path.resolve(rootDir, trimmed, "index.html");
    if (isInsideRoot(rootDir, indexFile) && isRegularFile(indexFile)) {
      return { status: 200, filePath: indexFile, redirect: null };
    }
  } else {
    // 2. Exact static asset match (e.g. "/assets/app.js", "/sitemap.xml", "/en/docs/guide/install.html")
    const exactFile = path.resolve(rootDir, trimmed);
    if (isInsideRoot(rootDir, exactFile) && isRegularFile(exactFile)) {
      return { status: 200, filePath: exactFile, redirect: null };
    }

    // 3. VitePress cleanUrls HTML file (e.g. "/en/docs/reference/cli" -> "en/docs/reference/cli.html")
    const htmlFile = path.resolve(rootDir, `${trimmed}.html`);
    if (isInsideRoot(rootDir, htmlFile) && isRegularFile(htmlFile)) {
      return { status: 200, filePath: htmlFile, redirect: null };
    }

    // 4. Directory without trailing slash (e.g. "/en/docs" -> redirect "/en/docs/")
    const dirIndex = path.resolve(rootDir, trimmed, "index.html");
    if (isInsideRoot(rootDir, dirIndex) && isRegularFile(dirIndex)) {
      return { status: 301, filePath: null, redirect: `/${trimmed}/` };
    }
  }

  // 5. Custom 404 page
  const notFoundFile = path.resolve(rootDir, "404.html");
  if (isRegularFile(notFoundFile)) {
    return { status: 404, filePath: notFoundFile, redirect: null };
  }
  return { status: 404, filePath: null, redirect: null };
}

export function contentTypeForFile(filePath) {
  const ext = path.extname(filePath).toLowerCase();
  return MIME_TYPES[ext] ?? "application/octet-stream";
}

export function createCleanUrlsRequestHandler(distDir) {
  const rootDir = path.resolve(distDir);
  if (!existsSync(rootDir) || !statSync(rootDir).isDirectory()) {
    throw new Error(`dist directory does not exist: ${rootDir}`);
  }

  return (req, res) => {
    const method = req.method ?? "GET";
    if (method !== "GET" && method !== "HEAD") {
      res.writeHead(405, { "Content-Type": "text/plain; charset=utf-8" });
      res.end("Method Not Allowed");
      return;
    }

    const reqUrl = req.url ?? "/";
    const rawPathname = reqUrl.split("?")[0].split("#")[0];
    const querySuffix = reqUrl.includes("?") ? `?${reqUrl.split("?")[1].split("#")[0]}` : "";
    const resolved = resolveCleanUrlPath(rootDir, rawPathname);

    if (resolved.status === 301 && resolved.redirect) {
      res.writeHead(301, { Location: `${resolved.redirect}${querySuffix}` });
      res.end();
      return;
    }

    if (!resolved.filePath) {
      res.writeHead(resolved.status, { "Content-Type": "text/plain; charset=utf-8" });
      res.end(resolved.status === 400 ? "Bad Request" : "Not Found");
      return;
    }

    const rawBody = readFileSync(resolved.filePath);
    const ext = path.extname(resolved.filePath).toLowerCase();
    const shouldGzip = COMPRESSIBLE_EXTENSIONS.has(ext) && acceptsGzip(req);
    const body = shouldGzip ? gzipSync(rawBody, { level: 6 }) : rawBody;
    const relFromRoot = path.relative(rootDir, resolved.filePath);
    const isHashedAsset = relFromRoot.startsWith(`assets${path.sep}`);
    const headers = {
      "Content-Type": contentTypeForFile(resolved.filePath),
      "Content-Length": String(body.byteLength),
      "Cache-Control": isHashedAsset ? "public, max-age=31536000, immutable" : "no-cache",
    };
    if (shouldGzip) {
      headers["Content-Encoding"] = "gzip";
      headers.Vary = "Accept-Encoding";
    }
    res.writeHead(resolved.status, headers);
    if (method === "HEAD") {
      res.end();
      return;
    }
    res.end(body);
  };
}

export async function startCleanUrlsServer(distDir, options = {}) {
  const host = options.host ?? "127.0.0.1";
  const port = options.port ?? 0;
  const server = http.createServer(createCleanUrlsRequestHandler(distDir));

  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, host, resolve);
  });

  const address = server.address();
  if (!address || typeof address === "string") {
    throw new Error("Unexpected server address type");
  }

  return {
    host,
    port: address.port,
    url: `http://${host}:${address.port}`,
    close: () =>
      new Promise((resolve, reject) => {
        server.close((err) => (err ? reject(err) : resolve()));
      }),
  };
}

export function computeMedian(values) {
  if (!Array.isArray(values) || values.length === 0) {
    throw new Error("computeMedian requires a non-empty array");
  }
  for (const value of values) {
    if (typeof value !== "number" || !Number.isFinite(value)) {
      throw new Error(`computeMedian received non-finite value: ${String(value)}`);
    }
  }
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  if (sorted.length % 2 === 1) {
    return sorted[mid];
  }
  return (sorted[mid - 1] + sorted[mid]) / 2;
}

export function summarizeLighthouseRuns(runs, budgets = PERFORMANCE_BUDGETS) {
  if (!Array.isArray(runs) || runs.length === 0) {
    throw new Error("summarizeLighthouseRuns requires at least one run");
  }

  const medianLcpMs = computeMedian(runs.map((run) => run.lcpMs));
  const medianCls = computeMedian(runs.map((run) => run.cls));
  const medianPerformance = computeMedian(runs.map((run) => run.performanceScore));
  const medianAccessibility = computeMedian(runs.map((run) => run.accessibilityScore));
  const medianBestPractices = computeMedian(runs.map((run) => run.bestPracticesScore));
  const medianSeo = computeMedian(runs.map((run) => run.seoScore));
  const minAccessibility = Math.min(...runs.map((run) => run.accessibilityScore));

  const failures = [];
  if (medianLcpMs > budgets.lcpMs) {
    failures.push(`median LCP ${Math.round(medianLcpMs)}ms exceeds budget ${budgets.lcpMs}ms`);
  }
  if (medianCls > budgets.cls) {
    failures.push(`median CLS ${medianCls.toFixed(4)} exceeds budget ${budgets.cls}`);
  }
  if (minAccessibility < 1) {
    failures.push(`minimum Accessibility score ${Math.round(minAccessibility * 100)} is below 100`);
  }

  return {
    runCount: runs.length,
    medianLcpMs,
    medianCls,
    medianPerformance,
    medianAccessibility,
    minAccessibility,
    medianBestPractices,
    medianSeo,
    budgets: { ...budgets },
    passedBudgets: failures.length === 0,
    budgetFailures: failures,
  };
}

export function extractFailingAudits(lhr, categoryId) {
  const category = lhr?.categories?.[categoryId];
  if (!category) {
    return [
      {
        id: `${categoryId}-category-missing`,
        title: `Lighthouse category "${categoryId}" missing from LHR`,
        score: 0,
        displayValue: null,
        nodes: [],
      },
    ];
  }
  const failing = [];
  for (const ref of category.auditRefs ?? []) {
    const audit = lhr.audits?.[ref.id];
    if (!audit) continue;
    const isError = audit.scoreDisplayMode === "error";
    if (!isError && (audit.score === null || audit.score >= 1)) continue;
    const items = Array.isArray(audit.details?.items) ? audit.details.items : [];
    const nodes = items
      .map((item) => ({
        selector: item?.node?.selector ?? null,
        snippet: item?.node?.snippet ?? null,
        explanation: item?.node?.explanation ?? null,
      }))
      .filter((node) => node.selector || node.snippet)
      .slice(0, 8);
    failing.push({
      id: audit.id ?? ref.id,
      title: audit.title ?? ref.id,
      score: isError ? 0 : audit.score,
      displayValue: isError
        ? (audit.errorMessage ?? "Audit errored")
        : (audit.displayValue ?? null),
      nodes,
    });
  }
  return failing;
}

export function mergeFailingAudits(runsFailures) {
  const byId = new Map();
  for (const [runIdx, list] of runsFailures.entries()) {
    for (const item of list) {
      const existing = byId.get(item.id);
      if (existing) {
        existing.failedRuns.push(runIdx + 1);
      } else {
        byId.set(item.id, { ...item, failedRuns: [runIdx + 1] });
      }
    }
  }
  return Array.from(byId.values());
}

export function parseQaCliArgs(argv, spec = {}) {
  const { usage = "", extraFlags = {} } = spec;
  const opts = {
    dist: "dist-production",
    baseUrl: null,
    reportJson: null,
    help: false,
  };
  for (const [key, def] of Object.entries(extraFlags)) {
    opts[key] = def.defaultValue;
  }

  const flagLookup = new Map();
  for (const [key, def] of Object.entries(extraFlags)) {
    flagLookup.set(def.flag, { key, def });
  }

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--help" || arg === "-h") {
      opts.help = true;
      return opts;
    }
    if (arg === "--dist" && argv[i + 1]) {
      opts.dist = argv[++i];
    } else if (arg === "--base-url" && argv[i + 1]) {
      opts.baseUrl = argv[++i].replace(/\/+$/, "");
    } else if (arg === "--report-json" && argv[i + 1]) {
      opts.reportJson = argv[++i];
    } else if (flagLookup.has(arg) && argv[i + 1]) {
      const { key, def } = flagLookup.get(arg);
      const raw = argv[++i];
      opts[key] = def.parse ? def.parse(raw) : raw;
    } else {
      const suffix = usage ? `\n${usage}` : "";
      throw new Error(`Unknown or incomplete argument: ${arg}${suffix}`);
    }
  }
  return opts;
}

export function writeJsonReport(reportPath, payload) {
  if (!reportPath) return;
  const resolved = path.resolve(reportPath);
  mkdirSync(path.dirname(resolved), { recursive: true });
  writeFileSync(resolved, `${JSON.stringify(payload, null, 2)}\n`, "utf-8");
}

export function findCachedNpxModule(relativeSubpath) {
  const npxRoot = path.join(os.homedir(), ".npm", "_npx");
  if (!existsSync(npxRoot)) {
    return null;
  }
  let entries;
  try {
    entries = readdirSync(npxRoot, { withFileTypes: true }).sort((a, b) =>
      a.name.localeCompare(b.name),
    );
  } catch {
    return null;
  }
  const matches = [];
  for (const entry of entries) {
    if (!entry.isDirectory()) continue;
    const candidate = path.join(npxRoot, entry.name, "node_modules", relativeSubpath);
    if (isRegularFile(candidate)) {
      matches.push(candidate);
    }
  }
  if (matches.length === 0) {
    return null;
  }
  matches.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs);
  return matches[0];
}

export async function loadOptionalModule(packageName, options = {}) {
  const { envVar, npxSubpath } = options;

  if (envVar && process.env[envVar]) {
    const customPath = path.resolve(process.env[envVar]);
    return import(pathToFileURL(customPath).href);
  }

  try {
    return await import(packageName);
  } catch {
    // Fall back to cached npx module when running in an offline local environment.
  }

  if (npxSubpath) {
    const cached = findCachedNpxModule(npxSubpath);
    if (cached) {
      return import(pathToFileURL(cached).href);
    }
  }

  const hint = envVar ? ` or set ${envVar}=/path/to/entry.mjs` : "";
  throw new Error(`Could not resolve module "${packageName}". Install it locally${hint}.`);
}
