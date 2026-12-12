# docs/site — independent RemGraph website sources

This repository builds and verifies the standalone RemGraph website (Simplified Chinese at `/`, English at `/en/`, and
Vietnamese at `/vi/`) directly from a single checkout, with no external upstream repository or sync token.

This file is for maintainers and is not published.

## Source layout (single source of truth)

| Path here                                                                                                                                          | Published at                                                                                                                 |
| -------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `src/index.md`, `src/en/index.md`, `src/vi/index.md`                                                                                               | `/`, `/en/`, `/vi/` (home pages)                                                                                             |
| `src/docs/index.md`, `src/en/docs/index.md`, `src/vi/docs/index.md`                                                                                | `/docs/`, `/en/docs/`, `/vi/docs/` (docs indexes)                                                                            |
| `docs/site/guide/`, `docs/site/reference/`, `docs/site/privacy.md`, `docs/site/developers.md` (and mirrors under `docs/site/en/`, `docs/site/vi/`) | `/docs/...`, `/en/docs/...`, `/vi/docs/...`                                                                                  |
| `docs/{cli,mcp,ui,languages,godot,troubleshooting}.md`                                                                                             | `/en/docs/reference/<name>` (with generated ZH/VI pointer pages at `/docs/reference/<name>` and `/vi/docs/reference/<name>`) |
| `docs/{architecture,data-model,equivalence,grammar-manifest,embedded-extraction,benchmark,benchmark-results,benchmark-comparison}.md`              | `/en/docs/dev/<name>` (with generated ZH/VI pointer pages at `/docs/dev/<name>` and `/vi/docs/dev/<name>`)                   |
| `docs/site/public/`                                                                                                                                | site root (`/rem-graph-logo.svg`, `/og/rem-graph-{zh,en,vi}.png`, `/screens/*.webp`, `/community/*`)                         |
| `src/.vitepress/`                                                                                                                                  | VitePress configuration, theme, and docs component renderers (`ScreenFigure`, `StatusTag`, `QrCode`)                         |
| `docs/site/tools/`, this file                                                                                                                      | not published                                                                                                                |

## Local preview and checks

From the repository root:

```sh
python3 scripts/docs-check.py
pnpm install --frozen-lockfile
pnpm dev
```

To run the exact preview and production builds and full post-build checks locally:

```sh
bash scripts/tests/site-pipeline.test.sh
pnpm build
python3 scripts/check-site-baseline.py src/.vitepress/dist preview
python3 scripts/check-site-dist.py src/.vitepress/dist preview

SITE_TARGET=production SITE_ORIGIN=https://remgraph.example pnpm build --outDir ./dist-production
python3 scripts/check-site-baseline.py dist-production production
python3 scripts/check-site-dist.py dist-production production --origin https://remgraph.example
```

`scripts/prepare-site.py` stages the VitePress tree into the gitignored `.site-stage/` directory, copies `docs/site/public/`,
generates ZH/VI pointer pages for the 14 canonical English references, emits `.site-stage/.vitepress/site-routes.json`, and
rewrites relative `.md` links from their real source paths to same-origin site URLs (or to the RemGraph repository on GitHub
for unpublished maintainer documents).

## Discoverability, `SITE_ORIGIN`, and `hreflang` policy

- **Configured origin (`SITE_ORIGIN`):** Base is always `/`; canonical URLs, `hreflang`, Open Graph URLs (`og:url`, `og:image`),
  and production `sitemap.xml` use `SITE_ORIGIN` (defaults to the RFC 2606 test origin `https://remgraph.example` until a
  production domain is finalized). Production builds reject upstream (`firlab.app`) and preview/local hostnames.
- **`hreflang="x-default"` decision:** Points to the English (`/en/...`) URL for every translated route group (home, docs index,
  guides, and info pages), because English is the international fallback language for developers and the canonical language of
  CLI/MCP/architecture references.
- **Pointer pages and EN-only references:** ZH/VI reference pointer pages (and any untranslated Tier 2 fallback page marked
  `pointer: true`) are excluded from `sitemap.xml` and all `hreflang` clusters, and carry `<meta name="robots" content="noindex, follow">`
  in production. Canonical EN-only reference pages are indexable in production `sitemap.xml` with self-canonical and no pointer
  `hreflang` alternates.
- **Preview vs. production:** Preview artifacts set `<meta name="robots" content="noindex">` on every page and omit `sitemap.xml`.
  Production artifacts emit `sitemap.xml` for all indexable pages (home + translated docs + 14 EN references) with localized
  `title`, `description`, `og:locale` (`zh_CN`, `en_US`, `vi_VN`), and 1200×630 `og:image` PNG cards (`/og/rem-graph-{zh,en,vi}.png`).

## Hosting & checksum-gated publishing (Cloudflare Pages)

RemGraph standardizes on **Cloudflare Pages** (Direct Upload via `wrangler pages deploy` from `.github/workflows/publish-site.yml`):

- **`cleanUrls` & static assets:** Cloudflare Pages resolves `/en/docs/reference/cli` → `en/docs/reference/cli.html` and serves `/404.html` natively.
- **Bundled `_worker.js` & `_headers`:** `scripts/prepare-site.py` compiles `src/cloudflare/worker.mjs` into `_worker.js` (with `siteTarget` locked to `"preview"` or `"production"`) and emits `_headers` directly inside each immutable archive:
  - Preview builds set `X-Robots-Tag: noindex, nofollow` in both `_worker.js` and `_headers`.
  - Production builds cache `/assets/*` as `public, max-age=31536000, immutable` and omit global `X-Robots-Tag`.
  - Setting `MAINTENANCE_MODE=1` (and optional `MAINTENANCE_RETRY_AFTER=300`) in Cloudflare Pages Environment Variables immediately serves a trilingual **HTTP 503** maintenance response with `Cache-Control: no-store, max-age=0` across every route without rebuilding or touching DNS.
- **GitHub Environments & variables:**
  - `website-preview` environment: secrets `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`; repo vars `CF_PAGES_PREVIEW_PROJECT`, optional `CF_PAGES_PREVIEW_URL`.
  - `website-production` environment (maintainer approval required): secrets `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`; repo vars `CF_PAGES_PRODUCTION_PROJECT`, `SITE_ORIGIN` (must be the real canonical `https://...` origin, never `https://remgraph.example`).
- **Zero-rebuild promotion:** `build-artifacts` packages and uploads `rem-graph-site-<sha>` with `SHA256SUMS`. `promote-production` (`workflow_dispatch`, `deploy_target=production`) downloads that exact artifact by `artifact_run_id` + `source_sha`, verifies `expected_archive_sha256` and `scripts/verify-site-release.py verify-archive --mode production`, deploys the extracted bytes, and verifies the live URL byte-for-byte with `verify-live --archive`.

## Writing rules

- **Relative `.md` links.** Link pages using real repository-relative `.md` paths so both GitHub and `scripts/docs-check.py`
  verify them before build; `scripts/prepare-site.py` rewrites them to site URLs automatically.
- **AS-BUILT.** Every command, flag, default and output must match the code and canonical references.
- **No unversioned performance claims.** Do not use `sub-millisecond` or `亚毫秒` in prose; `check-site-dist.py` rejects them.
- **Allowed docs components:** `<ScreenFigure src dark? width height alt caption? />`, `<StatusTag status="available | preview" />`,
  `<QrCode src alt caption? size? />`, and VitePress `<Badge>`.
- **Vietnamese terminology (`docs/site/vi/` & `src/vi/`):** Keep technical nouns `index`, `worktree`, `symbol`, `caller`,
  `callee`, `flow`, `trail` untranslated in technical prose (e.g., "lập index", "caller trực tiếp", "góc nhìn Flow"); never
  translate CLI commands, flags, environment variables, or MCP tool names.
