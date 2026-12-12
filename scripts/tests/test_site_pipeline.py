#!/usr/bin/env python3
"""Unit and regression tests for scripts/site_manifest.py, prepare-site.py, and check-site-dist.py."""

from __future__ import annotations

import importlib.util
from pathlib import Path
import struct
import sys
import tempfile
import unittest
from unittest import mock

SCRIPTS_DIR = Path(__file__).resolve().parent.parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import site_manifest  # noqa: E402
import site_seo  # noqa: E402


def load_module(name: str, filename: str):
    spec = importlib.util.spec_from_file_location(name, SCRIPTS_DIR / filename)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


prepare_site = load_module("prepare_site", "prepare-site.py")
check_site_dist = load_module("check_site_dist", "check-site-dist.py")


class PrepareSiteTests(unittest.TestCase):
    def setUp(self) -> None:
        self.url_map = site_manifest.source_to_site_url_map()
        self.src_doc = prepare_site.ROOT / "src" / "en" / "docs" / "index.md"

    def test_rewrite_href_published_page_preserves_query_and_fragment(self) -> None:
        rewritten = prepare_site.rewrite_href(
            "../../../docs/cli.md?tab=1#rem-graph-init",
            self.src_doc,
            self.url_map,
        )
        self.assertEqual(rewritten, "/docs/reference/cli?tab=1#rem-graph-init")

    def test_rewrite_href_unquotes_percent_encoded_path(self) -> None:
        rewritten = prepare_site.rewrite_href(
            "../../../docs/%63li.md#usage",
            self.src_doc,
            self.url_map,
        )
        self.assertEqual(rewritten, "/docs/reference/cli#usage")

    def test_rewrite_href_public_asset_maps_to_site_root(self) -> None:
        rewritten = prepare_site.rewrite_href(
            "../../../docs/site/public/rem-graph-logo.svg",
            self.src_doc,
            self.url_map,
        )
        self.assertEqual(rewritten, "/rem-graph-logo.svg")

    def test_rewrite_href_unpublished_repo_file_maps_to_github(self) -> None:
        rewritten = prepare_site.rewrite_href(
            "../../../docs/upstream-sync/UPSTREAM.md",
            self.src_doc,
            self.url_map,
        )
        self.assertEqual(
            rewritten,
            "https://github.com/HungNguyenThac/rem-graph/blob/main/docs/upstream-sync/UPSTREAM.md",
        )

    def test_rewrite_href_raises_when_escaping_repo_root(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "escapes repository root"):
            prepare_site.rewrite_href("../../../../../../../../etc/passwd", self.src_doc, self.url_map)

    def test_rewrite_href_raises_on_missing_in_root_target(self) -> None:
        with self.assertRaisesRegex(RuntimeError, "broken relative link target"):
            prepare_site.rewrite_href("../../../docs/does-not-exist.md", self.src_doc, self.url_map)

    def test_transform_markdown_handles_multi_backtick_code_spans(self) -> None:
        text = "Use ``foo `bar` [no](missing.md)`` then see [CLI](../../../docs/cli.md).\n"
        out = prepare_site.transform_markdown(text, self.src_doc, self.url_map)
        self.assertEqual(
            out,
            "Use ``foo `bar` [no](missing.md)`` then see [CLI](/docs/reference/cli).\n",
        )

    def test_transform_markdown_escapes_mustache_in_prose_and_link_labels_only(self) -> None:
        text = (
            "Prose {{x}} and `code {{y}}` and [label {{z}} `{{k}}`](../../../docs/cli.md)\n"
            "```txt\n"
            "{{fenced}} [not-a-link](missing.md)\n"
            "```\n"
        )
        out = prepare_site.transform_markdown(text, self.src_doc, self.url_map, escape_mustache=True)
        expected = (
            "Prose &#123;&#123;x&#125;&#125; and `code {{y}}` and "
            "[label &#123;&#123;z&#125;&#125; `{{k}}`](/docs/reference/cli)\n"
            "```txt\n"
            "{{fenced}} [not-a-link](missing.md)\n"
            "```\n"
        )
        self.assertEqual(out, expected)

    def test_transform_markdown_renders_mermaid_flowchart_to_svg(self) -> None:
        md = "```mermaid\ngraph LR\n  a[Extract] --> b[(SQLite)]\n  b --> a\n```\n"
        out = prepare_site.transform_markdown(md, self.src_doc, self.url_map, escape_mustache=True)
        self.assertIn('<div class="rg-mermaid-diagram"', out)
        self.assertIn("<svg ", out)
        self.assertIn("Extract", out)
        self.assertIn("SQLite", out)
        self.assertNotIn("```mermaid", out)

    def test_build_nojs_dark_css_copies_dark_landing_and_theme_tokens_from_custom_css(self) -> None:
        custom_css = prepare_site.SRC / ".vitepress" / "theme" / "custom.css"
        generated = prepare_site.build_nojs_dark_css(custom_css)
        self.assertIn("@media (prefers-color-scheme: dark)", generated)
        self.assertIn("--rgh-bg: #1b1b1f;", generated)
        self.assertIn("--rgh-ink: #f4f4f5;", generated)
        self.assertIn('.rg-status-tag[data-status="preview"]', generated)
        self.assertIn('.rg-screen-figure[data-has-dark="true"] .rg-screen-dark', generated)

    def test_build_nojs_dark_css_raises_without_token_markers(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            bad_css = Path(tmp) / "custom.css"
            bad_css.write_text(".dark { color-scheme: dark; }\n", encoding="utf-8")
            with self.assertRaisesRegex(RuntimeError, "@dark-tokens:start"):
                prepare_site.build_nojs_dark_css(bad_css)


class CheckSiteDistTests(unittest.TestCase):
    @staticmethod
    def _minimal_png_bytes(width: int = 1200, height: int = 630) -> bytes:
        return b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", width, height) + b"\x08\x02\x00\x00\x00"

    def _build_minimal_dist(
        self,
        dist: Path,
        mode: str = "production",
        origin: str = check_site_dist.DEFAULT_SITE_ORIGIN,
        repo_root: Path | None = None,
    ) -> None:
        (dist / "rem-graph-logo.svg").write_text("<svg/>", encoding="utf-8")
        (dist / "icons").mkdir(parents=True, exist_ok=True)
        (dist / "icons" / "shield.svg").write_text("<svg/>", encoding="utf-8")
        (dist / "nojs-dark.css").write_text("@media (prefers-color-scheme: dark) {}", encoding="utf-8")
        (dist / "og").mkdir(parents=True, exist_ok=True)
        for loc in site_manifest.LOCALES:
            (dist / "og" / f"rem-graph-{loc}.png").write_bytes(self._minimal_png_bytes(1200, 630))
        (dist / "screens").mkdir(parents=True, exist_ok=True)
        (dist / "screens" / "a-light.webp").write_bytes(b"img-light")
        (dist / "screens" / "a-dark.webp").write_bytes(b"img-dark")
        (dist / "community").mkdir(parents=True, exist_ok=True)
        (dist / "community" / "qr.jpg").write_bytes(b"qr")
        (dist / "_worker.js").write_text(
            f'/* MAINTENANCE_MODE status: 503 */ export default createWorker({{ siteTarget: "{mode}" }});\n',
            encoding="utf-8",
        )
        headers_lines = ["/*", "  X-Content-Type-Options: nosniff"]
        if mode == "preview":
            headers_lines.append("  X-Robots-Tag: noindex, nofollow")
        (dist / "_headers").write_text("\n".join(headers_lines) + "\n", encoding="utf-8")
        (dist / "404.html").write_text("<!doctype html><html><body>404</body></html>", encoding="utf-8")

        sitemap_entries: list[str] = []
        routes = check_site_dist.expected_routes(repo_root) if repo_root is not None else check_site_dist.expected_routes()
        manifest_urls = {url for url, _, _ in routes}
        seo_map = check_site_dist.build_expected_seo_map(routes)
        for url, locale, kind in routes:
            html_path = check_site_dist.route_to_html_path(dist, url)
            html_path.parent.mkdir(parents=True, exist_ok=True)
            lang = site_manifest.LOCALES[locale]["lang"]
            prefix = site_manifest.LOCALES[locale]["prefix"]
            suffix = url[len(prefix) :] if prefix else url
            if not suffix.startswith("/"):
                suffix = "/" + suffix
            peer_hrefs = []
            for other in site_manifest.LOCALES:
                if other == locale:
                    continue
                candidate = (site_manifest.LOCALES[other]["prefix"] + suffix) if suffix != "/" else (site_manifest.LOCALES[other]["prefix"] + "/")
                if kind.startswith("marketing:") and candidate not in manifest_urls:
                    candidate = site_manifest.LOCALES[other]["prefix"] + "/"
                peer_hrefs.append((other, candidate))
            peer_links = "".join(f'<a href="{href}">{other}</a>' for other, href in peer_hrefs)
            extra = ""
            h1_title = "Title"
            if kind == "home":
                h1_title = {
                    "zh": "面向 AI 编码助手的本机确定性代码图谱引擎",
                    "en": "The Code Graph Engine for AI Agents",
                    "vi": "Động cơ đồ thị mã nguồn cho AI Agents",
                }[locale]
                install_url = site_manifest.guide_url(locale, "guide/install.md")
                docs_url = site_manifest.hand_url(locale, "docs/index.md")
                tablist_label = {
                    "zh": "RemGraph 核心工作流",
                    "en": "RemGraph Core Workflows",
                    "vi": "Các luồng làm việc cốt lõi của RemGraph",
                }[locale]
                workloads = (
                    f'<div role="tablist" aria-label="{tablist_label}">'
                    '<button type="button" role="tab" id="rgh-wl-tab-terms-gate" aria-controls="rgh-wl-panel" aria-selected="true">Terms</button>'
                    '<button type="button" role="tab" id="rgh-wl-tab-business-flows" aria-controls="rgh-wl-panel" aria-selected="false">Flows</button>'
                    '<button type="button" role="tab" id="rgh-wl-tab-layer-lens" aria-controls="rgh-wl-panel" aria-selected="false">Layer-Lens</button>'
                    '<button type="button" role="tab" id="rgh-wl-tab-local-mcp" aria-controls="rgh-wl-panel" aria-selected="false">MCP</button>'
                    "</div>"
                    '<div id="rgh-wl-panel" role="tabpanel" aria-labelledby="rgh-wl-tab-terms-gate">Panel</div>'
                )
                extra = (
                    '<div class="rgh-root">'
                    f"{peer_links}"
                    '<img src="/icons/shield.svg" alt="" aria-hidden="true">'
                    f"{workloads}"
                    f'<a href="{install_url}">Install</a>'
                    f'<a href="{docs_url}">Docs</a>'
                    '<a href="/docs/reference/cli">CLI</a>'
                    '<a href="/docs/reference/mcp">MCP</a>'
                    "<pre>scripts/install.sh scripts/install.ps1 cargo install --locked --git</pre>"
                    "</div>"
                )
            elif kind == "docs-index":
                extra = (
                    '<a href="/docs/reference/cli">CLI</a>'
                    '<a href="/docs/reference/cli?v=1#top">CLI section</a>'
                    '<a href="/docs/reference/mcp">MCP</a>'
                )
            elif kind == "guide:guide/viewer.md":
                status_label = {"zh": "预览", "en": "Preview", "vi": "Bản xem trước"}[locale]
                figs = "".join(
                    '<figure class="rg-screen-figure" data-has-dark="true">'
                    '<img class="rg-screen-light" src="/screens/a-light.webp" alt="shot">'
                    '<img class="rg-screen-dark" src="/screens/a-dark.webp" alt="shot">'
                    "</figure>"
                    for _ in range(7)
                )
                extra = f'<span class="rg-status-tag" data-status="preview">{status_label}</span>{figs}'
            elif kind == "guide:reference/community.md":
                extra = '<p><a href="https://github.com/HungNguyenThac/rem-graph/issues">GitHub Issues</a></p>'
            elif kind.startswith("marketing:"):
                extra = f'<div class="rgh-root">{peer_links}<p>Marketing subpage</p></div>'
            elif kind.startswith(("ref-pointer:", "tier2-pointer:")):
                _, _, target_en = kind.split(":", 2)
                extra = f'<a href="{target_en}">EN</a>'
            elif url in {"/docs/dev/benchmark-comparison", "/docs/dev/equivalence"}:
                extra = "<p>Benchmarked against sunerpy/codegraph-rust.</p>"

            is_pointer = kind.startswith(("ref-pointer:", "tier2-pointer:"))
            robots_meta = (
                '<meta name="robots" content="noindex">'
                if mode == "preview"
                else ('<meta name="robots" content="noindex, follow">' if is_pointer else "")
            )
            canonical_url = f"{origin}{url}"
            og_locale = check_site_dist.OG_LOCALE_BY_LOCALE[locale]
            og_image = f"{origin}/og/rem-graph-{locale}.png"
            og_type = "website" if kind == "home" else "article"
            alts = site_seo.route_expected_hreflang(seo_map[url])
            hreflang_tags = "".join(
                f'<link rel="alternate" hreflang="{hlang}" href="{origin}{alt_path}">'
                for hlang, alt_path in alts.items()
            )
            alt_langs = seo_map[url].get("alternates", {})
            og_alt_tags = "".join(
                f'<meta property="og:locale:alternate" content="{site_seo.LANG_TO_OG_LOCALE[alt_lang]}">'
                for alt_lang in alt_langs
                if alt_lang in site_seo.LANG_TO_OG_LOCALE and site_seo.LANG_TO_OG_LOCALE[alt_lang] != og_locale
            )
            page_title = f"{h1_title} | RemGraph" if kind != "home" else "RemGraph — Local Code Graph"
            seo_head = (
                f"<title>{page_title}</title>"
                f'<meta name="description" content="RemGraph {locale} page description.">'
                f'<link rel="canonical" href="{canonical_url}">'
                f"{hreflang_tags}"
                f'<meta property="og:type" content="{og_type}">'
                '<meta property="og:site_name" content="RemGraph">'
                f'<meta property="og:title" content="{page_title}">'
                f'<meta property="og:description" content="RemGraph {locale} page description.">'
                f'<meta property="og:url" content="{canonical_url}">'
                f'<meta property="og:locale" content="{og_locale}">'
                f"{og_alt_tags}"
                f'<meta property="og:image" content="{og_image}">'
                '<meta property="og:image:width" content="1200">'
                '<meta property="og:image:height" content="630">'
                f'<meta property="og:image:alt" content="RemGraph {locale} social card">'
                '<meta name="twitter:card" content="summary_large_image">'
                f'<meta name="twitter:image" content="{og_image}">'
            )

            body_peers = "" if (kind == "home" or kind.startswith("marketing:")) else peer_links
            html_path.write_text(
                f'<!doctype html><html lang="{lang}"><head>'
                f'<meta name="color-scheme" content="light dark">'
                f'<noscript><link rel="stylesheet" href="/nojs-dark.css"></noscript>'
                f"{robots_meta}{seo_head}</head>"
                f'<body><h1 id="top">{h1_title}</h1>{body_peers}{extra}</body></html>',
                encoding="utf-8",
            )

            if mode == "production" and not is_pointer:
                xhtml_links = "".join(
                    f'<xhtml:link rel="alternate" hreflang="{hlang}" href="{origin}{alt_path}"/>'
                    for hlang, alt_path in alts.items()
                )
                sitemap_entries.append(f"<url><loc>{canonical_url}</loc>{xhtml_links}</url>")

        if mode == "production":
            (dist / "sitemap.xml").write_text(
                '<?xml version="1.0" encoding="UTF-8"?>'
                '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" '
                'xmlns:xhtml="http://www.w3.org/1999/xhtml">'
                + "".join(sitemap_entries)
                + "</urlset>",
                encoding="utf-8",
            )

    def _run_checker(
        self,
        dist: Path,
        mode: str = "production",
        origin: str | None = None,
        repo_root: Path | None = None,
    ) -> tuple[int, str, str]:
        from io import StringIO

        argv = ["check-site-dist.py", str(dist), mode]
        if origin is not None:
            argv.extend(["--origin", origin])
        if repo_root is not None:
            argv.extend(["--repo-root", str(repo_root)])
        out_buf, err_buf = StringIO(), StringIO()
        with (
            mock.patch.object(sys, "argv", argv),
            mock.patch.object(sys, "stdout", out_buf),
            mock.patch.object(sys, "stderr", err_buf),
        ):
            rc = check_site_dist.main()
        return rc, out_buf.getvalue(), err_buf.getvalue()

    def test_screen_figure_parser_rejects_missing_dark_image(self) -> None:
        parser = check_site_dist.DistPageParser()
        parser.feed(
            '<figure class="rg-screen-figure" data-has-dark="true">'
            '<img class="rg-screen-light" src="/screens/a-light.webp" alt="shot">'
            "</figure>"
        )
        self.assertEqual(parser.screen_figures_with_dark, 0)
        self.assertTrue(any("missing rendered .rg-screen-dark" in e for e in parser.screen_figure_errors))

    def test_screen_figure_parser_accepts_light_and_dark_pair(self) -> None:
        parser = check_site_dist.DistPageParser()
        parser.feed(
            '<figure class="rg-screen-figure" data-has-dark="true">'
            '<img class="rg-screen-light" src="/screens/a-light.webp" alt="shot">'
            '<img class="rg-screen-dark" src="/screens/a-dark.webp" alt="shot">'
            "</figure>"
        )
        self.assertEqual(parser.screen_figures_with_dark, 1)
        self.assertEqual(parser.screen_figure_errors, [])

    def test_minimal_dist_passes_including_query_anchor_and_allowlisted_codegraph_rust(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            rc, stdout, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 0, msg=stderr)
            self.assertIn("check-site-dist: OK", stdout)

    def test_rejects_codegraph_rust_on_non_allowlisted_page(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            install_html = dist / "docs" / "guide" / "install.html"
            install_html.write_text(
                install_html.read_text(encoding="utf-8").replace("</body>", "<p>codegraph-rust</p></body>"),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("/docs/guide/install: contains forbidden string 'codegraph-rust'", stderr)

    def test_rejects_forbidden_sub_ms_and_memgraph_asset_paths(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    "Panel", "Sub-ms local queries /sites/memgraph/media/foo.svg"
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("contains forbidden string 'sub-ms'", stderr)
            self.assertIn("contains forbidden string '/sites/memgraph/'", stderr)

    def test_rejects_unexpected_stray_html_outside_manifest(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            (dist / "stray-readme.html").write_text("<html><body>stray</body></html>", encoding="utf-8")
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("unexpected HTML page outside manifest: stray-readme.html", stderr)

    def test_rejects_unrendered_legacy_component_tag(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace("</body>", "<MemgraphHome /></body>"),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("unrendered custom component tag <MemgraphHome", stderr)

    def test_rejects_relative_link_escaping_dist_without_crashing(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace("</body>", '<a href="../../outside.html">bad</a></body>'),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("broken internal link '../../outside.html'", stderr)

    def test_rejects_home_color_scheme_missing_dark(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    '<meta name="color-scheme" content="light dark">',
                    '<meta name="color-scheme" content="light">',
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("missing <meta name='color-scheme' content='light dark'>", stderr)

    def test_rejects_missing_nojs_dark_css_asset_or_outside_noscript(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            (dist / "nojs-dark.css").unlink()
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("missing <noscript><link rel='stylesheet' href='/nojs-dark.css'></noscript>", stderr)

    def test_rejects_home_missing_install_command(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace("cargo install --locked --git", "removed"),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("home missing required install command snippet 'cargo install --locked --git'", stderr)

    def test_rejects_home_missing_visible_locale_switcher_or_workloads_aria(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "vi" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8")
                .replace('aria-controls="rgh-wl-panel"', "")
                .replace('href="/zh/"', 'href="/vi/"'),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("missing visible locale switcher link(s) inside .rgh-root", stderr)
            self.assertIn("workload tab 'rgh-wl-tab-terms-gate' missing aria-controls", stderr)

    def test_rejects_non_decorative_image_missing_alt(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    '<img src="/icons/shield.svg" alt="" aria-hidden="true">',
                    '<img src="/icons/shield.svg" alt="">',
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("index.html: image /icons/shield.svg missing alt text", stderr)

    def test_rejects_legacy_video_and_video_tag(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            (dist / "media").mkdir(parents=True, exist_ok=True)
            (dist / "media" / "usecase-demo-light.mp4").write_bytes(b"mp4")
            home_html = dist / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace("</div></body>", "<video></video></div></body>"),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("unexpected legacy video asset in dist: media/usecase-demo-light.mp4", stderr)
            self.assertIn("unexpected <video> tag on homepage", stderr)

    def test_rejects_mismatched_cloudflare_worker_or_preview_headers_in_production(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            (dist / "_worker.js").write_text(
                '/* MAINTENANCE_MODE status: 503 */ export default createWorker({ siteTarget: "preview" });\n',
                encoding="utf-8",
            )
            (dist / "_headers").write_text("/*\n  X-Robots-Tag: noindex, nofollow\n", encoding="utf-8")
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("_worker.js missing expected siteTarget: 'production'", stderr)
            self.assertIn("production _headers must not set global X-Robots-Tag: noindex", stderr)

    def test_marketing_subpage_discovery_and_seo_manifest(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            fake_repo = Path(tmp)
            (fake_repo / "src" / "docs").mkdir(parents=True)
            (fake_repo / "src" / "zh").mkdir(parents=True)
            (fake_repo / "src" / "vi").mkdir(parents=True)
            (fake_repo / "src" / "index.md").write_text("# Home\n", encoding="utf-8")
            (fake_repo / "src" / "docs" / "index.md").write_text("# Docs\n", encoding="utf-8")
            (fake_repo / "src" / "_draft.md").write_text("# Draft\n", encoding="utf-8")
            (fake_repo / "src" / "download.md").write_text("# Download\n", encoding="utf-8")
            (fake_repo / "src" / "zh" / "download.md").write_text("# Download\n", encoding="utf-8")
            (fake_repo / "src" / "zh" / "solo.md").write_text("# Solo\n", encoding="utf-8")
            (fake_repo / "src" / "compare").mkdir(parents=True)
            (fake_repo / "src" / "zh" / "compare").mkdir(parents=True)
            (fake_repo / "src" / "vi" / "compare").mkdir(parents=True)
            (fake_repo / "src" / "compare" / "grep-lsp.md").write_text("# Compare EN\n", encoding="utf-8")
            (fake_repo / "src" / "zh" / "compare" / "grep-lsp.md").write_text("# Compare ZH\n", encoding="utf-8")
            (fake_repo / "src" / "vi" / "compare" / "grep-lsp.md").write_text("# Compare VI\n", encoding="utf-8")
            (fake_repo / "src" / "compare" / "_notes.md").write_text("# Draft\n", encoding="utf-8")
            (fake_repo / "src" / "_drafts").mkdir(parents=True)
            (fake_repo / "src" / "_drafts" / "wip.md").write_text("# Draft dir\n", encoding="utf-8")
            (fake_repo / "src" / ".vitepress").mkdir(parents=True)
            (fake_repo / "src" / ".vitepress" / "notes.md").write_text("# Hidden dir\n", encoding="utf-8")

            found = site_manifest.discover_marketing_pages(fake_repo)
            self.assertEqual(
                found,
                [
                    ("en", "compare/grep-lsp"),
                    ("en", "download"),
                    ("zh", "compare/grep-lsp"),
                    ("zh", "download"),
                    ("zh", "solo"),
                    ("vi", "compare/grep-lsp"),
                ],
            )

            url_map = site_manifest.source_to_site_url_map(fake_repo)
            self.assertEqual(url_map["src/download.md"], "/download")
            self.assertEqual(url_map["src/zh/download.md"], "/zh/download")
            self.assertEqual(url_map["src/zh/solo.md"], "/zh/solo")
            self.assertEqual(url_map["src/compare/grep-lsp.md"], "/compare/grep-lsp")
            self.assertEqual(url_map["src/zh/compare/grep-lsp.md"], "/zh/compare/grep-lsp")
            self.assertEqual(url_map["src/vi/compare/grep-lsp.md"], "/vi/compare/grep-lsp")
            self.assertNotIn("src/_draft.md", url_map)
            self.assertNotIn("src/compare/_notes.md", url_map)
            self.assertNotIn("src/_drafts/wip.md", url_map)
            self.assertNotIn("src/.vitepress/notes.md", url_map)

            routes = check_site_dist.expected_routes(fake_repo)
            seo_map = check_site_dist.build_expected_seo_map(routes)
            self.assertIn("/download", seo_map)
            self.assertEqual(
                seo_map["/download"]["alternates"],
                {"en": "/download", "zh-CN": "/zh/download"},
            )
            self.assertEqual(seo_map["/download"]["xDefault"], "/download")
            self.assertEqual(
                seo_map["/compare/grep-lsp"]["alternates"],
                {
                    "en": "/compare/grep-lsp",
                    "zh-CN": "/zh/compare/grep-lsp",
                    "vi": "/vi/compare/grep-lsp",
                },
            )
            self.assertEqual(seo_map["/compare/grep-lsp"]["xDefault"], "/compare/grep-lsp")
            self.assertEqual(seo_map["/zh/solo"]["alternates"], {})
            self.assertIsNone(seo_map["/zh/solo"]["xDefault"])

            # Reserved slug collision must fail fast instead of shadowing /docs/ or /zh/
            (fake_repo / "src" / "docs.md").write_text("# Collision\n", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "reserved slug 'docs'"):
                site_manifest.discover_marketing_pages(fake_repo)

    def test_dist_checker_validates_partial_locale_marketing_subpages_and_shell_contract(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            fake_repo = Path(tmp) / "repo"
            dist = Path(tmp) / "dist"
            dist.mkdir(parents=True)
            (fake_repo / "src" / "zh").mkdir(parents=True)
            (fake_repo / "src" / "download.md").write_text("# Download\n", encoding="utf-8")
            (fake_repo / "src" / "zh" / "download.md").write_text("# Download\n", encoding="utf-8")
            (fake_repo / "src" / "zh" / "solo.md").write_text("# Solo\n", encoding="utf-8")

            # 1. Valid partial-locale marketing dist passes in production (SEO hreflang, sitemap, .rgh-root, peer links)
            self._build_minimal_dist(dist, mode="production", repo_root=fake_repo)
            rc, stdout, stderr = self._run_checker(dist, "production", repo_root=fake_repo)
            self.assertEqual(rc, 0, msg=stderr)
            self.assertIn("check-site-dist: OK", stdout)

            # 2. Missing <div class="rgh-root"> MarketingShell container must fail
            solo_html = dist / "zh" / "solo.html"
            solo_orig = solo_html.read_text(encoding="utf-8")
            solo_html.write_text(solo_orig.replace('class="rgh-root"', 'class="plain"'), encoding="utf-8")
            rc, _, stderr = self._run_checker(dist, "production", repo_root=fake_repo)
            self.assertEqual(rc, 1)
            self.assertIn("/zh/solo: missing rendered MarketingShell container <div class='rgh-root'>", stderr)
            solo_html.write_text(solo_orig, encoding="utf-8")

            # 3. Missing reciprocal peer link inside .rgh-root OR broken link to absent /vi/download must fail
            dl_html = dist / "download.html"
            dl_orig = dl_html.read_text(encoding="utf-8")
            dl_html.write_text(
                dl_orig.replace('href="/zh/download"', 'href="/zh/"').replace('href="/vi/"', 'href="/vi/download"'),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production", repo_root=fake_repo)
            self.assertEqual(rc, 1)
            self.assertIn("/download: missing reciprocal locale link(s): ['/zh/download']", stderr)
            self.assertIn("/download: missing visible locale switcher link(s) inside .rgh-root: ['/zh/download']", stderr)
            self.assertIn("download.html: broken internal link '/vi/download'", stderr)


if __name__ == "__main__":
    unittest.main()
