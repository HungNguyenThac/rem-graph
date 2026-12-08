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
        self.assertEqual(rewritten, "/en/docs/reference/cli?tab=1#rem-graph-init")

    def test_rewrite_href_unquotes_percent_encoded_path(self) -> None:
        rewritten = prepare_site.rewrite_href(
            "../../../docs/%63li.md#usage",
            self.src_doc,
            self.url_map,
        )
        self.assertEqual(rewritten, "/en/docs/reference/cli#usage")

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
            "Use ``foo `bar` [no](missing.md)`` then see [CLI](/en/docs/reference/cli).\n",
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
            "[label &#123;&#123;z&#125;&#125; `{{k}}`](/en/docs/reference/cli)\n"
            "```txt\n"
            "{{fenced}} [not-a-link](missing.md)\n"
            "```\n"
        )
        self.assertEqual(out, expected)

    def test_build_nojs_dark_css_copies_all_dark_blueprint_tokens_from_custom_css(self) -> None:
        custom_css = prepare_site.SRC / ".vitepress" / "theme" / "custom.css"
        generated = prepare_site.build_nojs_dark_css(custom_css)
        self.assertIn("@media (prefers-color-scheme: dark)", generated)
        self.assertIn("--rg-bp-paper: #0f172a;", generated)
        self.assertIn("--rg-bp-badge-dark-accent: #6ee7b7;", generated)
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
    ) -> None:
        (dist / "rem-graph-logo.svg").write_text("<svg/>", encoding="utf-8")
        (dist / "nojs-dark.css").write_text("@media (prefers-color-scheme: dark) {}", encoding="utf-8")
        (dist / "og").mkdir(parents=True, exist_ok=True)
        for loc in site_manifest.LOCALES:
            (dist / "og" / f"rem-graph-{loc}.png").write_bytes(self._minimal_png_bytes(1200, 630))
        (dist / "screens").mkdir(parents=True, exist_ok=True)
        (dist / "screens" / "a-light.webp").write_bytes(b"img-light")
        (dist / "screens" / "a-dark.webp").write_bytes(b"img-dark")
        (dist / "community").mkdir(parents=True, exist_ok=True)
        (dist / "community" / "qr.jpg").write_bytes(b"qr")
        (dist / "media").mkdir(parents=True, exist_ok=True)
        (dist / "media" / "usecase-demo-light-poster.webp").write_bytes(b"poster-light")
        (dist / "media" / "usecase-demo-dark-poster.webp").write_bytes(b"poster-dark")
        (dist / "assets").mkdir(parents=True, exist_ok=True)
        (dist / "assets" / "demo.worker-test.js").write_text("self.onmessage = () => {};", encoding="utf-8")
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
        for url, locale, kind in check_site_dist.expected_routes():
            html_path = check_site_dist.route_to_html_path(dist, url)
            html_path.parent.mkdir(parents=True, exist_ok=True)
            lang = site_manifest.LOCALES[locale]["lang"]
            prefix = site_manifest.LOCALES[locale]["prefix"]
            suffix = url[len(prefix) :] if prefix else url
            if not suffix.startswith("/"):
                suffix = "/" + suffix
            peer_links = "".join(
                f'<a href="{(site_manifest.LOCALES[other]["prefix"] + suffix) if suffix != "/" else (site_manifest.LOCALES[other]["prefix"] + "/")}">{other}</a>'
                for other in site_manifest.LOCALES
                if other != locale
            )
            extra = ""
            h1_title = "Title"
            if kind == "home":
                h1_title = "RemGraph"
                bp_figs = "".join(
                    f'<figure class="rg-bp-figure" data-scene="{scene}">'
                    f'<svg role="img" viewBox="{idx * 100} 0 490 315" aria-labelledby="rg-bp-{scene}-title">'
                    f'<title id="rg-bp-{scene}-title">Scene {scene}</title></svg>'
                    f"<figcaption>Caption {scene}</figcaption>"
                    "</figure>"
                    for idx, scene in enumerate(site_manifest.BLUEPRINT_SCENE_IDS)
                )
                install_url = site_manifest.guide_url(locale, "guide/install.md")
                docs_url = site_manifest.hand_url(locale, "docs/index.md")
                tablist_label = {
                    "zh": "对比 strip_ansi 所在的 Click 8.1.7 工作树",
                    "en": "Compare Click 8.1.7 worktrees for strip_ansi",
                    "vi": "So sánh hai worktree Click 8.1.7 cho strip_ansi",
                }[locale]
                lens_compare = (
                    f'<div class="rg-lens-compare">'
                    f'<div role="tablist" aria-label="{tablist_label}">'
                    f'<button type="button" role="tab" id="rg-lens-tab-a" aria-controls="rg-lens-panel-a" data-branch="a" aria-selected="true">Worktree A</button>'
                    f'<button type="button" role="tab" id="rg-lens-tab-b" aria-controls="rg-lens-panel-b" data-branch="b" aria-selected="false">Worktree B</button>'
                    "</div>"
                    '<div role="tabpanel" id="rg-lens-panel-a" data-branch="a" aria-labelledby="rg-lens-tab-a">main unstyle:591</div>'
                    '<div role="tabpanel" id="rg-lens-panel-b" data-branch="b" aria-labelledby="rg-lens-tab-b">fixture/plain-output plain_terminal_text:603</div>'
                    "</div>"
                )
                demo_chapters = "".join(
                    f'<button type="button" class="rg-demo-chapter-btn" aria-pressed="{"true" if i == 0 else "false"}">0{i + 1}</button>'
                    for i in range(6)
                )
                hero_demo = (
                    '<figure class="rg-demo-figure">'
                    '<button type="button" class="rg-demo-play-btn">Pause demo</button>'
                    '<img class="rg-demo-poster rg-demo-poster-light" src="/media/usecase-demo-light-poster.webp" alt="Light demo poster">'
                    '<img class="rg-demo-poster rg-demo-poster-dark" src="/media/usecase-demo-dark-poster.webp" alt="Dark demo poster">'
                    '<canvas class="rg-demo-canvas" role="img" aria-label="Live isometric canvas animation"></canvas>'
                    f"{demo_chapters}"
                    "</figure>"
                )
                extra = (
                    f"{hero_demo}{bp_figs}{lens_compare}"
                    f'<a href="{install_url}">Install</a>'
                    f'<a href="{docs_url}">Docs</a>'
                    '<a href="/en/docs/reference/cli">CLI</a>'
                    '<a href="/en/docs/reference/mcp">MCP</a>'
                    "<pre>scripts/install.sh scripts/install.ps1 cargo install --locked --git</pre>"
                )
            elif kind == "docs-index":
                extra = (
                    '<a href="/en/docs/reference/cli">CLI</a>'
                    '<a href="/en/docs/reference/cli?v=1#top">CLI section</a>'
                    '<a href="/en/docs/reference/mcp">MCP</a>'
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
                extra = (
                    '<figure class="rg-qr-code">'
                    '<img src="/community/qr.jpg" alt="qr">'
                    "<figcaption>WeChat</figcaption>"
                    "</figure>"
                )
            elif kind.startswith("ref-pointer:"):
                _, _, target_en = kind.split(":", 2)
                extra = f'<a href="{target_en}">EN</a>'
            elif url in {"/en/docs/dev/benchmark-comparison", "/en/docs/dev/equivalence"}:
                extra = "<p>Benchmarked against sunerpy/codegraph-rust.</p>"

            is_pointer = kind.startswith("ref-pointer:")
            robots_meta = (
                '<meta name="robots" content="noindex">'
                if mode == "preview"
                else ('<meta name="robots" content="noindex, follow">' if is_pointer else "")
            )
            canonical_url = f"{origin}{url}"
            og_locale = check_site_dist.OG_LOCALE_BY_LOCALE[locale]
            og_image = f"{origin}/og/rem-graph-{locale}.png"
            og_type = "website" if kind == "home" else "article"
            alts = check_site_dist.route_translated_alternates(url, locale, kind)
            hreflang_tags = "".join(
                f'<link rel="alternate" hreflang="{hlang}" href="{origin}{alt_path}">'
                for hlang, alt_path in alts.items()
            )
            og_alt_tags = (
                "".join(
                    f'<meta property="og:locale:alternate" content="{check_site_dist.OG_LOCALE_BY_LOCALE[other]}">'
                    for other in site_manifest.LOCALES
                    if other != locale
                )
                if alts
                else ""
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

            html_path.write_text(
                f'<!doctype html><html lang="{lang}"><head>'
                f'<meta name="color-scheme" content="light dark">'
                f'<noscript><link rel="stylesheet" href="/nojs-dark.css"></noscript>'
                f"{robots_meta}{seo_head}</head>"
                f'<body><h1 id="top">{h1_title}</h1>{peer_links}{extra}</body></html>',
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
    ) -> tuple[int, str, str]:
        from io import StringIO

        argv = ["check-site-dist.py", str(dist), mode]
        if origin is not None:
            argv.extend(["--origin", origin])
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
            install_html = dist / "en" / "docs" / "guide" / "install.html"
            install_html.write_text(
                install_html.read_text(encoding="utf-8").replace("</body>", "<p>codegraph-rust</p></body>"),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("/en/docs/guide/install: contains forbidden string 'codegraph-rust'", stderr)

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
                home_html.read_text(encoding="utf-8").replace("</body>", "<HomeSteps /></body>"),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("unrendered custom component tag <HomeSteps", stderr)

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

    def test_rejects_home_missing_blueprint_scene(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "en" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace('data-scene="flows"', 'data-scene="other"'),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("/en/: home blueprint scenes=", stderr)

    def test_rejects_home_blueprint_missing_accessible_title(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "vi" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    '<title id="rg-bp-terms-title">Scene terms</title>',
                    '<title id="rg-bp-terms-title"></title>',
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("missing SVG aria-labelledby resolving to non-empty <title>", stderr)

    def test_rejects_home_blueprint_conflicting_aria_label_and_labelledby(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "en" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    'aria-labelledby="rg-bp-terms-title"',
                    'aria-label="Duplicate" aria-labelledby="rg-bp-terms-title"',
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("sets both aria-label and aria-labelledby on <svg>", stderr)

    def test_rejects_home_color_scheme_missing_dark(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "en" / "index.html"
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

        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    '<noscript><link rel="stylesheet" href="/nojs-dark.css"></noscript>',
                    '<link rel="stylesheet" href="/nojs-dark.css">',
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("missing <noscript><link rel='stylesheet' href='/nojs-dark.css'></noscript>", stderr)

    def test_rejects_duplicate_blueprint_svg_id(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "en" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    "</body>", '<span id="rg-bp-terms-title">dup</span></body>'
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("duplicate blueprint SVG id 'rg-bp-terms-title'", stderr)

    def test_rejects_home_missing_install_command(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace("scripts/install.ps1", "removed"),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("home missing required install command snippet 'scripts/install.ps1'", stderr)

    def test_rejects_home_missing_layer_lens_tablist(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "vi" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace('role="tablist"', 'role="group"'),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("missing localized Layer-Lens role='tablist' aria-label", stderr)

    def test_rejects_home_layer_lens_hidden_panel_in_ssr(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "en" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    'id="rg-lens-panel-b" data-branch="b"',
                    'id="rg-lens-panel-b" data-branch="b" hidden',
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("Layer-Lens tabpanel 'b' must not be hidden in SSR HTML", stderr)

    def test_rejects_home_layer_lens_missing_branch_caller(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace("plain_terminal_text:603", "removed"),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("Layer-Lens tabpanel 'b' missing verified T2 evidence token 'plain_terminal_text:603'", stderr)

    def test_rejects_home_layer_lens_missing_or_mismatched_aria_controls(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "en" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(' aria-controls="rg-lens-panel-a"', ""),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("Layer-Lens tab 'a' missing aria-controls", stderr)

        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "en" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    'aria-controls="rg-lens-panel-b"',
                    'aria-controls="rg-lens-panel-wrong"',
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("Layer-Lens tab 'b' aria-controls='rg-lens-panel-wrong', expected 'rg-lens-panel-b'", stderr)

    def test_rejects_home_vi_layer_lens_english_tablist_label(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "vi" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    "So sánh hai worktree Click 8.1.7 cho strip_ansi",
                    "Compare Click 8.1.7 worktrees for strip_ansi",
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("missing localized Layer-Lens role='tablist' aria-label containing 'So sánh'", stderr)

    def test_lens_tabpanel_parser_handles_void_elements(self) -> None:
        parser = check_site_dist.DistPageParser()
        parser.feed(
            '<div role="tabpanel" id="rg-lens-panel-a" data-branch="a" aria-labelledby="rg-lens-tab-a">'
            '<p>main<br><img src="/x.png" alt="x"><br />unstyle:591</p>'
            "</div>"
            '<div role="tabpanel" id="rg-lens-panel-b" data-branch="b" aria-labelledby="rg-lens-tab-b">'
            "<p>fixture/plain-output plain_terminal_text:603</p>"
            "</div>"
        )
        self.assertEqual(set(parser.lens_panels.keys()), {"a", "b"})
        self.assertEqual(parser.lens_panels["a"][0], "rg-lens-panel-a")
        self.assertIn("unstyle:591", parser.lens_panels["a"][3])
        self.assertIn("plain_terminal_text:603", parser.lens_panels["b"][3])

    def test_rejects_home_demo_missing_dark_poster_or_chapter_buttons(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "en" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    '<img class="rg-demo-poster rg-demo-poster-dark" src="/media/usecase-demo-dark-poster.webp" alt="Dark demo poster">',
                    "",
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("HeroIsometricDemo missing dark WebP poster", stderr)

        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "en" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8").replace(
                    '<button type="button" class="rg-demo-chapter-btn" aria-pressed="false">06</button>',
                    "",
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("HeroIsometricDemo expected 6 scene jump buttons, got 5", stderr)

    def test_rejects_missing_demo_worker_bundle_and_legacy_video(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            (dist / "assets" / "demo.worker-test.js").unlink()
            (dist / "media" / "usecase-demo-light.mp4").write_bytes(b"mp4")
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("missing compiled demo.worker-*.js Web Worker bundle", stderr)
            self.assertIn("unexpected legacy video asset in dist: media/usecase-demo-light.mp4", stderr)

    def test_rejects_home_video_tag_and_invalid_chapter_aria_pressed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            home_html = dist / "en" / "index.html"
            home_html.write_text(
                home_html.read_text(encoding="utf-8")
                .replace(
                    'class="rg-demo-chapter-btn" aria-pressed="true"',
                    'class="rg-demo-chapter-btn" aria-pressed="false"',
                )
                .replace("</figure>", "<video src='/media/demo.mp4'></video></figure>", 1),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("must expose one aria-pressed='true' and five 'false'", stderr)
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


if __name__ == "__main__":
    unittest.main()
