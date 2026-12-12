#!/usr/bin/env python3
"""Fail-closed post-build verification of the entire RemGraph website dist.

Checks against scripts/site_manifest.py:
- All expected routes exist with correct <html lang>, robots noindex mode, and non-empty <h1>
- Reciprocal locale links across ZH, EN and VI (including visible links inside .rgh-root on homepages)
- Every internal link resolves to an existing HTML/asset file AND valid DOM #id anchor
- Every rendered <img> exists in dist with alt text (empty alt allowed only on decorative aria-hidden/presentation imgs)
- Custom components (<ScreenFigure>, <StatusTag>, <QrCode>, <HomePage>) actually rendered
- Homepage renders localized 4-tab workload tablist/tabpanel, 3 install snippets, dark-mode no-JS fallback, and localized links
- Docs indexes link to same-origin CLI/MCP references (not GitHub)
- Zero legacy/banned string leakage (firlab.app, codegraph-rust, /rem-graph/, /sites/memgraph/, sub-ms, sub-millisecond, 亚毫秒)
"""

from __future__ import annotations

import argparse
from html.parser import HTMLParser
import os
from pathlib import Path
import sys
from urllib.parse import unquote

from site_manifest import (
    ALLOWED_CUSTOM_COMPONENTS,
    FORBIDDEN_DIST_SUBSTRINGS,
    FORBIDDEN_DIST_SUBSTRINGS_ALLOWLIST,
    LEGACY_FORBIDDEN_COMPONENTS,
    LOCALES,
    REQUIRED_HOME_INSTALL_SNIPPETS,
    guide_url,
    hand_url,
)
from site_seo import (
    DEFAULT_SITE_ORIGIN,
    OG_LOCALES as OG_LOCALE_BY_LOCALE,
    build_expected_seo_map,
    expected_routes_for_repo,
    is_pointer_kind,
    normalize_site_origin,
    verify_og_assets,
    verify_page_seo,
    verify_sitemap,
)

REPO_ROOT = Path(__file__).resolve().parent.parent


HTML_VOID_ELEMENTS: frozenset[str] = frozenset(
    {
        "area",
        "base",
        "br",
        "col",
        "embed",
        "hr",
        "img",
        "input",
        "link",
        "meta",
        "param",
        "source",
        "track",
        "wbr",
    }
)


class DistPageParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.lang: str | None = None
        self.noindex = False
        self._in_head = False
        self._in_head_title = False
        self._head_title_buf: list[str] = []
        self.page_title = ""
        self.description = ""
        self.canonical_links: list[str] = []
        self.hreflang_links: dict[str, list[str]] = {}
        self.og_meta: dict[str, list[str]] = {}
        self.twitter_meta: dict[str, list[str]] = {}
        self.ids: set[str] = set()
        self.links: list[str] = []
        self.landing_links: list[str] = []
        self.images: list[tuple[str, str, bool]] = []
        self.has_h1 = False
        self._in_h1 = False
        self.h1_text: list[str] = []
        self.screen_figures_with_dark = 0
        self.screen_figure_errors: list[str] = []
        self._in_screen_figure = False
        self._figure_has_dark_attr = False
        self._figure_light_imgs = 0
        self._figure_dark_imgs = 0
        self.status_tags: list[tuple[str, str]] = []
        self._in_status_tag = False
        self._current_status = ""
        self._status_buf: list[str] = []
        self.qr_codes = 0
        self.figcaptions: list[str] = []
        self._in_figcaption = False
        self._figcaption_buf: list[str] = []
        self.color_scheme_meta = False
        self._in_noscript = False
        self.nojs_dark_link_in_noscript = False
        self.has_landing_root = False
        self._landing_depth = 0
        self.tablist_labels: list[str] = []
        self.workload_tabs: list[tuple[str, str, str]] = []
        self.tabpanels: dict[str, str] = {}
        self.video_tags = 0
        self._skip_text_depth = 0
        self._text_buf: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        attr_map = {k: (v or "") for k, v in attrs}
        elem_id = attr_map.get("id")
        if elem_id:
            self.ids.add(elem_id)

        if tag in {"script", "style"}:
            self._skip_text_depth += 1

        classes = set(attr_map.get("class", "").split())
        if self._landing_depth > 0:
            if tag not in HTML_VOID_ELEMENTS:
                self._landing_depth += 1
        elif "rgh-root" in classes:
            self.has_landing_root = True
            if tag not in HTML_VOID_ELEMENTS:
                self._landing_depth = 1

        role = attr_map.get("role", "").strip()
        if role == "tablist":
            self.tablist_labels.append(attr_map.get("aria-label", "").strip())
        elif role == "tab" and tag == "button":
            tab_id = attr_map.get("id", "").strip()
            if tab_id.startswith("rgh-wl-tab-"):
                self.workload_tabs.append(
                    (
                        tab_id,
                        attr_map.get("aria-controls", "").strip(),
                        attr_map.get("aria-selected", "").strip(),
                    )
                )
        elif role == "tabpanel":
            panel_id = attr_map.get("id", "").strip()
            if panel_id:
                self.tabpanels[panel_id] = attr_map.get("aria-labelledby", "").strip()

        if tag == "html":
            self.lang = attr_map.get("lang")
        elif tag == "head":
            self._in_head = True
        elif tag == "title" and self._in_head:
            self._in_head_title = True
            self._head_title_buf = []
        elif tag == "noscript":
            self._in_noscript = True
        elif tag == "link":
            rel_tokens = set(attr_map.get("rel", "").lower().split())
            href_val = attr_map.get("href", "").strip()
            if self._in_noscript and "stylesheet" in rel_tokens and href_val == "/nojs-dark.css":
                self.nojs_dark_link_in_noscript = True
            if self._in_head:
                if "canonical" in rel_tokens and href_val:
                    self.canonical_links.append(href_val)
                if "alternate" in rel_tokens and attr_map.get("hreflang", "").strip():
                    hlang = attr_map.get("hreflang", "").strip()
                    self.hreflang_links.setdefault(hlang, []).append(href_val)
        elif tag == "meta":
            meta_name = attr_map.get("name", "").lower()
            meta_prop = attr_map.get("property", "").lower()
            meta_content_raw = attr_map.get("content", "").strip()
            meta_content = meta_content_raw.lower()
            if meta_name == "robots" and "noindex" in meta_content:
                self.noindex = True
            elif meta_name == "color-scheme" and "light" in meta_content and "dark" in meta_content:
                self.color_scheme_meta = True
            elif meta_name == "description" and meta_content_raw:
                self.description = meta_content_raw
            elif meta_name.startswith("twitter:") and meta_content_raw:
                self.twitter_meta.setdefault(meta_name, []).append(meta_content_raw)
            if meta_prop.startswith("og:") and meta_content_raw:
                self.og_meta.setdefault(meta_prop, []).append(meta_content_raw)
        elif tag == "a":
            href = attr_map.get("href", "")
            if href:
                self.links.append(href)
                if self._landing_depth > 0:
                    self.landing_links.append(href)
        elif tag == "img":
            src = attr_map.get("src", "")
            alt = attr_map.get("alt", "")
            is_decorative = (
                attr_map.get("aria-hidden", "").lower() == "true"
                or attr_map.get("role", "").lower() == "presentation"
            )
            if src:
                self.images.append((src, alt, is_decorative))
                if self._in_screen_figure:
                    if "rg-screen-light" in classes:
                        self._figure_light_imgs += 1
                    if "rg-screen-dark" in classes:
                        self._figure_dark_imgs += 1
        elif tag == "video":
            self.video_tags += 1
        elif tag == "h1":
            self._in_h1 = True
        elif tag == "figure":
            if "rg-screen-figure" in classes:
                self._in_screen_figure = True
                self._figure_has_dark_attr = attr_map.get("data-has-dark") == "true"
                self._figure_light_imgs = 0
                self._figure_dark_imgs = 0
            if "rg-qr-code" in classes:
                self.qr_codes += 1
        elif tag == "span":
            if "rg-status-tag" in classes:
                self._in_status_tag = True
                self._current_status = attr_map.get("data-status", "")
                self._status_buf = []
        elif tag == "figcaption":
            self._in_figcaption = True
            self._figcaption_buf = []

    def handle_endtag(self, tag: str) -> None:
        if tag in {"script", "style"} and self._skip_text_depth > 0:
            self._skip_text_depth -= 1
        if self._landing_depth > 0 and tag not in HTML_VOID_ELEMENTS:
            self._landing_depth -= 1
        if tag == "head":
            self._in_head = False
        elif tag == "title" and self._in_head_title:
            self._in_head_title = False
            self.page_title = "".join(self._head_title_buf).strip()
        if tag == "noscript":
            self._in_noscript = False
        if tag == "h1" and self._in_h1:
            self._in_h1 = False
            if "".join(self.h1_text).strip():
                self.has_h1 = True
        elif tag == "span" and self._in_status_tag:
            self._in_status_tag = False
            self.status_tags.append((self._current_status, "".join(self._status_buf).strip()))
        elif tag == "figure" and self._in_screen_figure:
            self._in_screen_figure = False
            if self._figure_light_imgs < 1:
                self.screen_figure_errors.append("ScreenFigure missing rendered .rg-screen-light <img>")
            if self._figure_has_dark_attr:
                if self._figure_dark_imgs < 1:
                    self.screen_figure_errors.append(
                        "ScreenFigure with data-has-dark='true' missing rendered .rg-screen-dark <img>"
                    )
                elif self._figure_light_imgs >= 1:
                    self.screen_figures_with_dark += 1
        elif tag == "figcaption" and self._in_figcaption:
            self._in_figcaption = False
            caption_text = "".join(self._figcaption_buf).strip()
            self.figcaptions.append(caption_text)

    def handle_data(self, data: str) -> None:
        if self._skip_text_depth == 0:
            self._text_buf.append(data)
        if self._in_head_title:
            self._head_title_buf.append(data)
        if self._in_h1:
            self.h1_text.append(data)
        if self._in_status_tag:
            self._status_buf.append(data)
        if self._in_figcaption:
            self._figcaption_buf.append(data)


def route_to_html_path(dist: Path, url: str) -> Path:
    clean = url.lstrip("/")
    if not clean or url.endswith("/"):
        return dist / clean / "index.html"
    return dist / f"{clean}.html"


def resolve_dist_target(dist: Path, path_part: str) -> Path | None:
    clean = unquote(path_part).lstrip("/")
    if not clean:
        cand = dist / "index.html"
        return cand if cand.is_file() else None
    exact = dist / clean
    if exact.is_file():
        return exact
    if exact.is_dir() and (exact / "index.html").is_file():
        return exact / "index.html"
    html_file = dist / f"{clean}.html"
    if html_file.is_file():
        return html_file
    return None


def expected_routes(repo_root: Path | None = REPO_ROOT) -> list[tuple[str, str, str]]:
    """Return list of (url, locale_key, kind), detecting optional Tier-2 VI pointer fallbacks."""
    return expected_routes_for_repo(repo_root)


def route_translated_alternates(url: str, locale: str, kind: str) -> dict[str, str]:
    """Return expected BCP-47 hreflang -> path map (plus x-default) for translated routes."""
    if kind.startswith(("ref-", "tier2-pointer:")):
        return {}
    prefix = LOCALES[locale]["prefix"]
    suffix = url[len(prefix) :] if prefix else url
    if not suffix.startswith("/"):
        suffix = "/" + suffix
    alts: dict[str, str] = {}
    for other, info in LOCALES.items():
        alt_path = (info["prefix"] + suffix) if suffix != "/" else (info["prefix"] + "/")
        alts[info["lang"]] = alt_path
    alts["x-default"] = alts["en"]
    return alts


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dist", type=Path)
    parser.add_argument("mode", choices=["preview", "production"])
    parser.add_argument(
        "--origin",
        default=os.environ.get("SITE_ORIGIN", "").strip() or DEFAULT_SITE_ORIGIN,
        help=f"Configured site origin for canonical, hreflang, OG, and sitemap checks (default: {DEFAULT_SITE_ORIGIN})",
    )
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=REPO_ROOT,
        help="Repository root used to detect optional Tier-2 VI pointer fallbacks",
    )
    args = parser.parse_args()

    try:
        site_origin = normalize_site_origin(args.origin, args.mode)
    except ValueError as exc:
        print(f"check-site-dist: ERROR: {exc}", file=sys.stderr)
        return 1

    dist = args.dist.resolve()
    if not dist.is_dir():
        print(f"check-site-dist: ERROR: dist directory not found: {dist}", file=sys.stderr)
        return 1

    errors: list[str] = []
    parsed_by_file: dict[Path, DistPageParser] = {}
    routes = expected_routes(args.repo_root.resolve())
    manifest_urls = {url for url, _, _ in routes}
    zh_marketing_paths = {
        url for url, loc, kind in routes if loc == "zh" and kind.startswith("marketing:")
    }
    seo_map = build_expected_seo_map(routes)

    # 1. Parse and check all manifest routes
    for url, locale, kind in routes:
        html_path = route_to_html_path(dist, url)
        if not html_path.is_file():
            errors.append(f"missing manifest page for {url} (expected {html_path.relative_to(dist)})")
            continue

        raw_html = html_path.read_text(encoding="utf-8")
        page = DistPageParser()
        page.feed(raw_html)
        parsed_by_file[html_path] = page

        expected_lang = LOCALES[locale]["lang"]
        if page.lang != expected_lang:
            errors.append(f"{url}: lang={page.lang!r}, expected {expected_lang!r}")

        is_pointer = is_pointer_kind(kind)
        want_noindex = args.mode == "preview" or is_pointer
        if page.noindex != want_noindex:
            errors.append(f"{url}: noindex={page.noindex}, expected {want_noindex} for mode={args.mode}")

        if not page.has_h1:
            errors.append(f"{url}: missing non-empty <h1>")

        errors.extend(verify_page_seo(url, locale, kind, page, site_origin, seo_map[url]))

        for fig_err in page.screen_figure_errors:
            errors.append(f"{url}: {fig_err}")

        # Raw unrendered custom component tag check
        for tag_name in (*sorted(ALLOWED_CUSTOM_COMPONENTS), *LEGACY_FORBIDDEN_COMPONENTS):
            if f"<{tag_name}" in raw_html:
                errors.append(f"{url}: unrendered custom component tag <{tag_name}")

        # Forbidden legacy / banned string check (case-insensitive)
        lowered = raw_html.lower()
        for bad in FORBIDDEN_DIST_SUBSTRINGS:
            if bad.lower() in lowered:
                errors.append(f"{url}: contains forbidden string {bad!r}")
        for bad, allowed_urls in FORBIDDEN_DIST_SUBSTRINGS_ALLOWLIST.items():
            if url not in allowed_urls and bad.lower() in lowered:
                errors.append(f"{url}: contains forbidden string {bad!r}")

        # Reciprocal locale link check
        prefix = LOCALES[locale]["prefix"]
        suffix = url[len(prefix) :] if prefix else url
        if not suffix.startswith("/"):
            suffix = "/" + suffix
        expected_peers = {
            (LOCALES[other]["prefix"] + suffix) if suffix != "/" else (LOCALES[other]["prefix"] + "/")
            for other in LOCALES
            if other != locale
        }
        if kind.startswith("marketing:"):
            expected_peers &= manifest_urls
        link_set = set(page.links)
        missing_peers = expected_peers - link_set
        if missing_peers:
            errors.append(f"{url}: missing reciprocal locale link(s): {sorted(missing_peers)}")

        # Kind-specific assertions
        if kind == "home":
            if not page.has_landing_root:
                errors.append(f"{url}: missing rendered HomePage container <div class='rgh-root'>")
            if not page.color_scheme_meta:
                errors.append(f"{url}: missing <meta name='color-scheme' content='light dark'>")
            if not page.nojs_dark_link_in_noscript or not (dist / "nojs-dark.css").is_file():
                errors.append(
                    f"{url}: missing <noscript><link rel='stylesheet' href='/nojs-dark.css'></noscript> or /nojs-dark.css asset"
                )

            # Verify visible reciprocal locale switcher links inside .rgh-root (not only hidden .VPNav)
            landing_link_set = set(page.landing_links)
            missing_visible_peers = expected_peers - landing_link_set
            if missing_visible_peers:
                errors.append(
                    f"{url}: missing visible locale switcher link(s) inside .rgh-root: {sorted(missing_visible_peers)}"
                )
            if locale != "zh":
                for href in sorted(landing_link_set):
                    base_href = href.split("#", 1)[0].split("?", 1)[0]
                    if base_href in zh_marketing_paths and base_href not in expected_peers:
                        errors.append(
                            f"{url}: cross-locale marketing link leaks to ZH route {base_href!r} "
                            f"(expected {prefix}{base_href})"
                        )

            # Verify localized 4-tab workloads ARIA contract
            want_tablist_token = {"zh": "工作流", "en": "Workflows", "vi": "luồng làm việc"}[locale]
            if not any(want_tablist_token in lbl for lbl in page.tablist_labels):
                errors.append(
                    f"{url}: missing localized workloads role='tablist' aria-label containing {want_tablist_token!r}, "
                    f"got {page.tablist_labels!r}"
                )
            if len(page.workload_tabs) != 4:
                errors.append(f"{url}: expected 4 workload tabs, got {len(page.workload_tabs)}")
            else:
                selected_vals = sorted(sel for _, _, sel in page.workload_tabs)
                if selected_vals != ["false", "false", "false", "true"]:
                    errors.append(
                        f"{url}: workload tabs must expose one aria-selected='true' and three 'false', got {selected_vals!r}"
                    )
                for tab_id, controls, sel in page.workload_tabs:
                    if not controls:
                        errors.append(f"{url}: workload tab {tab_id!r} missing aria-controls")
                    elif controls not in page.tabpanels:
                        errors.append(
                            f"{url}: workload tab {tab_id!r} aria-controls={controls!r} does not resolve to role='tabpanel'"
                        )
                    elif sel == "true" and page.tabpanels[controls] != tab_id:
                        errors.append(
                            f"{url}: workload tabpanel {controls!r} aria-labelledby={page.tabpanels[controls]!r}, expected {tab_id!r}"
                        )

            if page.video_tags > 0:
                errors.append(f"{url}: unexpected <video> tag on homepage")

            visible_text = "".join(page._text_buf)
            for snippet in REQUIRED_HOME_INSTALL_SNIPPETS:
                if snippet not in visible_text:
                    errors.append(f"{url}: home missing required install command snippet {snippet!r}")
            for required_home_link in (
                guide_url(locale, "guide/install.md"),
                hand_url(locale, "docs/index.md"),
                "/docs/reference/cli",
                "/docs/reference/mcp",
            ):
                if required_home_link not in landing_link_set:
                    errors.append(f"{url}: home missing visible same-origin link to {required_home_link}")

        elif kind == "docs-index":
            for required_ref in ("/docs/reference/cli", "/docs/reference/mcp"):
                if required_ref not in link_set:
                    errors.append(f"{url}: docs index missing same-origin link to {required_ref}")
            for href in page.links:
                if "github.com/HungNguyenThac/rem-graph/blob/main/docs/cli.md" in href or "github.com/HungNguyenThac/rem-graph/blob/main/docs/mcp.md" in href:
                    errors.append(f"{url}: docs index still points CLI/MCP to GitHub instead of same origin: {href}")

        elif kind == "guide:guide/viewer.md":
            if page.screen_figures_with_dark < 7:
                errors.append(f"{url}: expected >=7 ScreenFigure light/dark blocks, found {page.screen_figures_with_dark}")
            want_status = {"zh": "预览", "en": "Preview", "vi": "Bản xem trước"}[locale]
            if ("preview", want_status) not in page.status_tags:
                errors.append(f"{url}: missing rendered StatusTag ('preview', {want_status!r}), got {page.status_tags}")

        elif kind == "guide:reference/community.md":
            if "https://github.com/HungNguyenThac/rem-graph/issues" not in link_set:
                errors.append(f"{url}: missing official GitHub Issues link")
            if "wechat-official-account" in "".join(page.links) or "六月水蓝" in "".join(page._text_buf):
                errors.append(f"{url}: leaked upstream WeChat channel reference")

        elif kind.startswith("marketing:"):
            if not page.has_landing_root:
                errors.append(f"{url}: missing rendered MarketingShell container <div class='rgh-root'>")
            if not page.color_scheme_meta:
                errors.append(f"{url}: missing <meta name='color-scheme' content='light dark'>")
            if not page.nojs_dark_link_in_noscript or not (dist / "nojs-dark.css").is_file():
                errors.append(
                    f"{url}: missing <noscript><link rel='stylesheet' href='/nojs-dark.css'></noscript> or /nojs-dark.css asset"
                )
            landing_link_set = set(page.landing_links)
            missing_visible_peers = expected_peers - landing_link_set
            if missing_visible_peers:
                errors.append(
                    f"{url}: missing visible locale switcher link(s) inside .rgh-root: {sorted(missing_visible_peers)}"
                )
            if locale != "zh":
                for href in sorted(landing_link_set):
                    base_href = href.split("#", 1)[0].split("?", 1)[0]
                    if base_href in zh_marketing_paths and base_href not in expected_peers:
                        errors.append(
                            f"{url}: cross-locale marketing link leaks to ZH route {base_href!r} "
                            f"(expected {prefix}{base_href})"
                        )

        elif kind.startswith(("ref-pointer:", "tier2-pointer:")):
            _, _, target_en = kind.split(":", 2)
            if target_en not in link_set:
                errors.append(f"{url}: pointer page missing link to {target_en}")

    # 1b. Reject unexpected extra HTML pages outside the manifest (+ VitePress 404.html)
    expected_html_files = set(parsed_by_file.keys()) | {dist / "404.html"}
    for html_file in sorted(dist.rglob("*.html")):
        if html_file not in expected_html_files:
            errors.append(f"unexpected HTML page outside manifest: {html_file.relative_to(dist).as_posix()}")

    # 1c. Ensure legacy mp4/webm video files are absent from dist
    media_dir = dist / "media"
    if media_dir.is_dir():
        for stray_video in sorted(list(media_dir.glob("*.mp4")) + list(media_dir.glob("*.webm"))):
            errors.append(f"unexpected legacy video asset in dist: {stray_video.relative_to(dist).as_posix()}")

    # 1d. Verify localized 1200x630 Open Graph PNG assets
    errors.extend(verify_og_assets(dist))

    # 1e. Verify sitemap.xml (absent in preview, exact indexable route set + hreflang in production)
    errors.extend(verify_sitemap(dist, args.mode, site_origin, routes, seo_map))

    # 1f. Verify Cloudflare Pages _worker.js (HTTP 503 switch) and _headers match build mode
    cf_worker = dist / "_worker.js"
    if not cf_worker.is_file() or cf_worker.stat().st_size == 0:
        errors.append("missing Cloudflare Pages _worker.js in dist root")
    else:
        worker_text = cf_worker.read_text(encoding="utf-8")
        if "__SITE_TARGET__" in worker_text:
            errors.append("_worker.js still contains unreplaced __SITE_TARGET__ placeholder")
        if f'siteTarget: "{args.mode}"' not in worker_text:
            errors.append(f"_worker.js missing expected siteTarget: {args.mode!r}")
        if "MAINTENANCE_MODE" not in worker_text or "status: 503" not in worker_text:
            errors.append("_worker.js missing Launch #1 HTTP 503 MAINTENANCE_MODE handler")

    cf_headers = dist / "_headers"
    if not cf_headers.is_file() or cf_headers.stat().st_size == 0:
        errors.append("missing Cloudflare Pages _headers in dist root")
    else:
        headers_text = cf_headers.read_text(encoding="utf-8")
        has_noindex_header = "X-Robots-Tag: noindex" in headers_text
        if args.mode == "preview" and not has_noindex_header:
            errors.append("preview _headers must set X-Robots-Tag: noindex")
        elif args.mode == "production" and has_noindex_header:
            errors.append("production _headers must not set global X-Robots-Tag: noindex")

    # 2. Crawl every internal link, anchor and image on every parsed page
    for html_path, page in parsed_by_file.items():
        rel_page = html_path.relative_to(dist).as_posix()

        for src, alt, is_decorative in page.images:
            if src.startswith(("http://", "https://", "data:")):
                continue
            if not src.startswith("/"):
                errors.append(f"{rel_page}: non-root image src {src!r}")
                continue
            asset = dist / unquote(src.lstrip("/"))
            if not asset.is_file() or asset.stat().st_size == 0:
                errors.append(f"{rel_page}: missing or empty image asset {src}")
            if not alt.strip() and not is_decorative and not src.endswith("rem-graph-logo.svg"):
                errors.append(f"{rel_page}: image {src} missing alt text")

        for href in page.links:
            if href.startswith(("http://", "https://", "mailto:", "tel:", "javascript:")):
                continue
            path_part, has_hash, frag = href.partition("#")
            path_part, _, _ = path_part.partition("?")
            if not path_part:
                target_file = html_path
            elif path_part.startswith("/"):
                target_file = resolve_dist_target(dist, path_part)
            else:
                resolved_rel = (html_path.parent / unquote(path_part)).resolve()
                try:
                    rel_target = resolved_rel.relative_to(dist).as_posix()
                except ValueError:
                    target_file = None
                else:
                    target_file = resolve_dist_target(dist, rel_target)

            if target_file is None:
                errors.append(f"{rel_page}: broken internal link {href!r}")
                continue

            if has_hash and frag and target_file.suffix == ".html":
                target_page = parsed_by_file.get(target_file)
                if target_page is None:
                    target_page = DistPageParser()
                    target_page.feed(target_file.read_text(encoding="utf-8"))
                    parsed_by_file[target_file] = target_page
                decoded_frag = unquote(frag)
                if decoded_frag not in target_page.ids and decoded_frag.lower() not in {i.lower() for i in target_page.ids}:
                    errors.append(f"{rel_page}: missing anchor #{decoded_frag} in {target_file.relative_to(dist).as_posix()}")

    if errors:
        for err in errors[:50]:
            print(f"check-site-dist: ERROR: {err}", file=sys.stderr)
        if len(errors) > 50:
            print(f"check-site-dist: ... and {len(errors) - 50} more error(s)", file=sys.stderr)
        print(f"check-site-dist: FAIL ({len(errors)} problem(s))", file=sys.stderr)
        return 1

    print(
        f"check-site-dist: OK ({len(routes)} manifest pages, mode={args.mode}; "
        f"links, anchors, images, renderers, locale switches, and leak guards verified)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
