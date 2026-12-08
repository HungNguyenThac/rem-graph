#!/usr/bin/env python3
"""Unit and regression tests for T8 SEO staging (descriptions, hreflang manifest, pointer exclusion)."""

from __future__ import annotations

import importlib.util
from io import StringIO
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

SCRIPTS_DIR = Path(__file__).resolve().parent.parent
TESTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))
if str(TESTS_DIR) not in sys.path:
    sys.path.insert(0, str(TESTS_DIR))

import site_manifest  # noqa: E402
import site_seo  # noqa: E402
import test_site_pipeline  # noqa: E402


def load_module(name: str, filename: str):
    spec = importlib.util.spec_from_file_location(name, SCRIPTS_DIR / filename)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


prepare_site = load_module("prepare_site_seo", "prepare-site.py")
check_site_dist = load_module("check_site_dist_seo", "check-site-dist.py")


class PrepareSiteSeoTests(unittest.TestCase):
    def test_extract_lead_description_strips_markdown_and_component_tags(self) -> None:
        md = (
            '# The browser viewer <StatusTag status="preview" />\n\n'
            "This page shows how to open **RemGraph** via [`rem-graph ui`](/en/docs/reference/ui).\n\n"
            "Second paragraph ignored.\n"
        )
        desc = prepare_site.extract_lead_description(md)
        self.assertEqual(desc, "This page shows how to open RemGraph via rem-graph ui.")

    def test_extract_lead_description_skips_fences_and_lists_and_uses_blockquote_fallback(self) -> None:
        md = (
            "# Equivalence\n\n"
            "> AS-BUILT contract: ordinary symbol IDs use `generate_node_id`.\n\n"
            "- bullet item\n"
        )
        desc = prepare_site.extract_lead_description(md)
        self.assertEqual(desc, "AS-BUILT contract: ordinary symbol IDs use generate_node_id.")

    def test_extract_lead_description_handles_single_line_script_and_style_tags(self) -> None:
        md = (
            "<script setup>import Demo from './Demo.vue'</script>\n"
            "<style>.x { color: red; }</style>\n\n"
            "# Guide\n\n"
            "Real lead paragraph after single-line tags.\n"
        )
        self.assertEqual(
            prepare_site.extract_lead_description(md),
            "Real lead paragraph after single-line tags.",
        )

    def test_ensure_frontmatter_description_preserves_existing_description(self) -> None:
        md = "---\ndescription: Existing custom description.\npageClass: rg-home\n---\n\n# RemGraph\n"
        self.assertEqual(prepare_site.ensure_frontmatter_description(md, "Fallback"), md)

    def test_ensure_frontmatter_description_handles_nested_and_empty_top_level_keys(self) -> None:
        nested = "---\nhero:\n  description: Nested card copy.\n---\n\n# Home\n\nTop-level prose.\n"
        updated_nested = prepare_site.ensure_frontmatter_description(nested, "Fallback")
        self.assertIn('\ndescription: "Top-level prose."\n', updated_nested)
        self.assertIn("  description: Nested card copy.", updated_nested)

        for empty_line in ("description:", 'description: ""', "description: ''"):
            blank = f"---\n{empty_line}\naside: false\n---\n\n# Guide\n\nFilled from prose.\n"
            updated_blank = prepare_site.ensure_frontmatter_description(blank, "Fallback")
            fm_block = updated_blank.split("---", 2)[1]
            top_level_desc_lines = [l for l in fm_block.splitlines() if l.startswith("description:")]
            self.assertEqual(top_level_desc_lines, ['description: "Filled from prose."'])

    def test_normalize_site_origin_matches_url_origin_and_rejects_credentials(self) -> None:
        self.assertEqual(
            site_seo.normalize_site_origin("https://RemGraph.EXAMPLE:443///", "production"),
            "https://remgraph.example",
        )
        self.assertEqual(
            site_seo.normalize_site_origin("https://RemGraph.example:8443/", "production"),
            "https://remgraph.example:8443",
        )
        with self.assertRaisesRegex(ValueError, "credentials"):
            site_seo.normalize_site_origin("https://user:pass@remgraph.example", "production")
        with self.assertRaisesRegex(ValueError, "preview/local host"):
            site_seo.normalize_site_origin("https://[::1]:4173", "production")
        with self.assertRaisesRegex(ValueError, "preview/local host"):
            site_seo.normalize_site_origin("https://0.0.0.0", "production")

    def test_ensure_frontmatter_description_injects_into_existing_or_new_frontmatter(self) -> None:
        plain = "# Install\n\nInstall `rem-graph` locally in one command.\n"
        with_fm = prepare_site.ensure_frontmatter_description(plain, "Fallback")
        self.assertTrue(with_fm.startswith('---\ndescription: "Install rem-graph locally in one command."\n---\n'))

        existing_fm = "---\naside: false\n---\n\n# Guide\n\nLocal index guide.\n"
        updated = prepare_site.ensure_frontmatter_description(existing_fm, "Fallback")
        self.assertIn('description: "Local index guide."', updated)
        self.assertIn("aside: false", updated)

    def test_pointer_page_content_includes_localized_description_and_pointer_flag(self) -> None:
        zh = prepare_site.pointer_page_content("zh", "CLI 参考", "/en/docs/reference/cli")
        vi = prepare_site.pointer_page_content("vi", "Tham chiếu CLI", "/en/docs/reference/cli")
        self.assertIn("pointer: true", zh)
        self.assertIn("description:", zh)
        self.assertIn("CLI 参考", zh)
        self.assertIn("pointer: true", vi)
        self.assertIn("description:", vi)
        self.assertIn("Tham chiếu CLI", vi)

    def test_build_route_seo_manifest_excludes_pointers_and_sets_x_default_to_en(self) -> None:
        staged = [
            {"url": "/", "locale": "zh", "group": "/", "pointer": False},
            {"url": "/en/", "locale": "en", "group": "/", "pointer": False},
            {"url": "/vi/", "locale": "vi", "group": "/", "pointer": False},
            # Tier 2 fallback: VI is a pointer, ZH & EN are translated
            {"url": "/docs/privacy", "locale": "zh", "group": "/docs/privacy", "pointer": False},
            {"url": "/en/docs/privacy", "locale": "en", "group": "/docs/privacy", "pointer": False},
            {"url": "/vi/docs/privacy", "locale": "vi", "group": "/docs/privacy", "pointer": True},
            # EN-only canonical reference: ZH & VI are pointers
            {"url": "/en/docs/reference/cli", "locale": "en", "group": "/docs/reference/cli", "pointer": False},
            {"url": "/docs/reference/cli", "locale": "zh", "group": "/docs/reference/cli", "pointer": True},
            {"url": "/vi/docs/reference/cli", "locale": "vi", "group": "/docs/reference/cli", "pointer": True},
        ]
        manifest = prepare_site.build_route_seo_manifest(staged)
        self.assertEqual(manifest["xDefaultDecision"], "en")
        routes = manifest["routes"]

        # 3-locale translated home
        self.assertEqual(
            routes["/"]["alternates"],
            {"zh-CN": "/", "en": "/en/", "vi": "/vi/"},
        )
        self.assertEqual(routes["/"]["xDefault"], "/en/")
        self.assertEqual(routes["/vi/"]["ogLocale"], "vi_VN")
        self.assertFalse(routes["/"]["pointer"])

        # Tier 2 fallback: VI pointer excluded from ZH & EN alternates, and VI itself has no alternates
        self.assertEqual(
            routes["/docs/privacy"]["alternates"],
            {"zh-CN": "/docs/privacy", "en": "/en/docs/privacy"},
        )
        self.assertEqual(routes["/docs/privacy"]["xDefault"], "/en/docs/privacy")
        self.assertTrue(routes["/vi/docs/privacy"]["pointer"])
        self.assertEqual(routes["/vi/docs/privacy"]["alternates"], {})
        self.assertIsNone(routes["/vi/docs/privacy"]["xDefault"])

        # EN-only reference: no alternates, pointers marked pointer=True
        self.assertFalse(routes["/en/docs/reference/cli"]["pointer"])
        self.assertEqual(routes["/en/docs/reference/cli"]["alternates"], {})
        self.assertIsNone(routes["/en/docs/reference/cli"]["xDefault"])
        self.assertTrue(routes["/docs/reference/cli"]["pointer"])
        self.assertTrue(routes["/vi/docs/reference/cli"]["pointer"])


class CheckSiteDistSeoTests(unittest.TestCase):
    def setUp(self) -> None:
        self._helper = test_site_pipeline.CheckSiteDistTests()

    def _build_minimal_dist(self, dist: Path, mode: str = "production", origin: str | None = None) -> None:
        if origin is None:
            self._helper._build_minimal_dist(dist, mode=mode)
        else:
            self._helper._build_minimal_dist(dist, mode=mode, origin=origin)

    def _run_checker(
        self,
        dist: Path,
        mode: str = "production",
        origin: str | None = None,
        repo_root: Path | None = None,
    ) -> tuple[int, str, str]:
        if repo_root is None:
            return self._helper._run_checker(dist, mode=mode, origin=origin)
        argv = ["check-site-dist.py", str(dist), mode, "--repo-root", str(repo_root)]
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

    @staticmethod
    def _minimal_png_bytes(width: int = 1200, height: int = 630) -> bytes:
        return test_site_pipeline.CheckSiteDistTests._minimal_png_bytes(width, height)
    def test_accepts_custom_origin_in_production_and_preview_without_sitemap(self) -> None:
        custom_origin = "https://docs.remgraph-staging.example"
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production", origin=custom_origin)
            rc, stdout, stderr = self._run_checker(dist, "production", origin=custom_origin)
            self.assertEqual(rc, 0, msg=stderr)
            self.assertIn("check-site-dist: OK", stdout)

        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="preview", origin=custom_origin)
            rc, stdout, stderr = self._run_checker(dist, "preview", origin=custom_origin)
            self.assertEqual(rc, 0, msg=stderr)
            self.assertIn("check-site-dist: OK", stdout)

    def test_rejects_preview_sitemap_and_upstream_or_preview_origin(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="preview")
            (dist / "sitemap.xml").write_text("<urlset/>", encoding="utf-8")
            rc, _, stderr = self._run_checker(dist, "preview")
            self.assertEqual(rc, 1)
            self.assertIn("preview dist must not emit sitemap.xml", stderr)

        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            rc1, _, err1 = self._run_checker(dist, "production", origin="https://firlab.app")
            rc2, _, err2 = self._run_checker(dist, "production", origin="https://preview.remgraph.example")
            self.assertEqual(rc1, 1)
            self.assertIn("upstream host", err1)
            self.assertEqual(rc2, 1)
            self.assertIn("preview/local host", err2)

    def test_rejects_wrong_og_locale_wrong_og_dimensions_and_missing_x_default(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            vi_home = dist / "vi" / "index.html"
            vi_home.write_text(
                vi_home.read_text(encoding="utf-8")
                .replace('<meta property="og:locale" content="vi_VN">', '<meta property="og:locale" content="en_US">')
                .replace('<link rel="alternate" hreflang="x-default" href="https://remgraph.example/en/">', ""),
                encoding="utf-8",
            )
            (dist / "og" / "rem-graph-vi.png").write_bytes(self._minimal_png_bytes(800, 400))
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("/vi/: og:locale=['en_US'], expected ['vi_VN']", stderr)
            self.assertIn("/vi/: hreflang=", stderr)
            self.assertIn("invalid or missing OG image og/rem-graph-vi.png: dimensions=(800, 400)", stderr)

    def test_rejects_pointer_in_sitemap_pointer_without_noindex_and_en_ref_hreflang_to_pointer(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            zh_ptr = dist / "docs" / "reference" / "cli.html"
            zh_ptr.write_text(
                zh_ptr.read_text(encoding="utf-8").replace('<meta name="robots" content="noindex, follow">', ""),
                encoding="utf-8",
            )
            en_ref = dist / "en" / "docs" / "reference" / "cli.html"
            en_ref.write_text(
                en_ref.read_text(encoding="utf-8").replace(
                    "</head>",
                    '<link rel="alternate" hreflang="zh-CN" href="https://remgraph.example/docs/reference/cli"></head>',
                ),
                encoding="utf-8",
            )
            sm = dist / "sitemap.xml"
            sm.write_text(
                sm.read_text(encoding="utf-8").replace(
                    "</urlset>",
                    "<url><loc>https://remgraph.example/docs/reference/cli</loc></url></urlset>",
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("/docs/reference/cli: noindex=False, expected True", stderr)
            self.assertIn("/en/docs/reference/cli: hreflang=", stderr)
            self.assertIn("sitemap.xml contains unexpected/pointer URL(s): ['https://remgraph.example/docs/reference/cli']", stderr)

    def test_rejects_wrong_canonical_wrong_og_image_and_mutated_sitemap_xhtml_links(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production")
            en_install = dist / "en" / "docs" / "guide" / "install.html"
            en_install.write_text(
                en_install.read_text(encoding="utf-8")
                .replace(
                    '<link rel="canonical" href="https://remgraph.example/en/docs/guide/install">',
                    '<link rel="canonical" href="https://remgraph.example/docs/guide/install">',
                )
                .replace(
                    '<meta property="og:image" content="https://remgraph.example/og/rem-graph-en.png">',
                    '<meta property="og:image" content="https://remgraph.example/og/rem-graph-zh.png">',
                ),
                encoding="utf-8",
            )
            sm = dist / "sitemap.xml"
            sm.write_text(
                sm.read_text(encoding="utf-8").replace(
                    '<xhtml:link rel="alternate" hreflang="x-default" href="https://remgraph.example/en/docs/guide/install"/>',
                    '<xhtml:link rel="alternate" hreflang="x-default" href="https://remgraph.example/docs/guide/install"/>',
                    1,
                ),
                encoding="utf-8",
            )
            rc, _, stderr = self._run_checker(dist, "production")
            self.assertEqual(rc, 1)
            self.assertIn("/en/docs/guide/install: canonical=", stderr)
            self.assertIn("/en/docs/guide/install: og:image=", stderr)
            self.assertIn("sitemap.xml https://remgraph.example/docs/guide/install: xhtml:link=", stderr)

    def test_accepts_uppercase_origin_and_default_443_port_matching_url_origin(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            dist = Path(tmp)
            self._build_minimal_dist(dist, mode="production", origin="https://remgraph.example")
            for raw_origin in ("https://RemGraph.EXAMPLE", "https://remgraph.example:443"):
                rc, stdout, stderr = self._run_checker(dist, "production", origin=raw_origin)
                self.assertEqual(rc, 0, msg=f"{raw_origin}: {stderr}")
                self.assertIn("check-site-dist: OK", stdout)

    def test_supports_tier2_vi_pointer_fallback_in_dist_checker_and_sitemap(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            fake_repo = root / "repo"
            for page_rel in site_manifest.ALL_TRANSLATED_PAGES:
                if page_rel == "privacy.md":
                    continue
                target = fake_repo / site_manifest.guide_source_rel("vi", page_rel)
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text("# Stub\n", encoding="utf-8")

            dist = root / "dist"
            dist.mkdir()
            self._build_minimal_dist(dist, mode="production")

            # Transform /vi/docs/privacy into a Tier-2 EN pointer and update ZH/EN alternates + sitemap
            vi_priv = dist / "vi" / "docs" / "privacy.html"
            vi_priv.write_text(
                vi_priv.read_text(encoding="utf-8")
                .replace("</head>", '<meta name="robots" content="noindex, follow"></head>')
                .replace('<link rel="alternate" hreflang="zh-CN" href="https://remgraph.example/docs/privacy">', "")
                .replace('<link rel="alternate" hreflang="en" href="https://remgraph.example/en/docs/privacy">', "")
                .replace('<link rel="alternate" hreflang="vi" href="https://remgraph.example/vi/docs/privacy">', "")
                .replace('<link rel="alternate" hreflang="x-default" href="https://remgraph.example/en/docs/privacy">', "")
                .replace('<meta property="og:locale:alternate" content="zh_CN">', "")
                .replace('<meta property="og:locale:alternate" content="en_US">', ""),
                encoding="utf-8",
            )
            for sibling in (dist / "docs" / "privacy.html", dist / "en" / "docs" / "privacy.html"):
                sibling.write_text(
                    sibling.read_text(encoding="utf-8")
                    .replace('<link rel="alternate" hreflang="vi" href="https://remgraph.example/vi/docs/privacy">', "")
                    .replace('<meta property="og:locale:alternate" content="vi_VN">', ""),
                    encoding="utf-8",
                )
            sm = dist / "sitemap.xml"
            sm_text = sm.read_text(encoding="utf-8")
            sm_text = sm_text.replace(
                '<url><loc>https://remgraph.example/vi/docs/privacy</loc>'
                '<xhtml:link rel="alternate" hreflang="zh-CN" href="https://remgraph.example/docs/privacy"/>'
                '<xhtml:link rel="alternate" hreflang="en" href="https://remgraph.example/en/docs/privacy"/>'
                '<xhtml:link rel="alternate" hreflang="vi" href="https://remgraph.example/vi/docs/privacy"/>'
                '<xhtml:link rel="alternate" hreflang="x-default" href="https://remgraph.example/en/docs/privacy"/></url>',
                "",
            ).replace(
                '<xhtml:link rel="alternate" hreflang="vi" href="https://remgraph.example/vi/docs/privacy"/>',
                "",
            )
            sm.write_text(sm_text, encoding="utf-8")

            rc, stdout, stderr = self._run_checker(dist, "production", repo_root=fake_repo)
            self.assertEqual(rc, 0, msg=stderr)
            self.assertIn("check-site-dist: OK", stdout)

            # Mutate: leaking the Tier-2 VI pointer back into sitemap must fail
            sm.write_text(
                sm.read_text(encoding="utf-8").replace(
                    "</urlset>",
                    "<url><loc>https://remgraph.example/vi/docs/privacy</loc></url></urlset>",
                ),
                encoding="utf-8",
            )
            rc_bad, _, stderr_bad = self._run_checker(dist, "production", repo_root=fake_repo)
            self.assertEqual(rc_bad, 1)
            self.assertIn("https://remgraph.example/vi/docs/privacy", stderr_bad)


if __name__ == "__main__":
    unittest.main()
