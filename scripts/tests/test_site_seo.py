#!/usr/bin/env python3
"""Unit and regression tests for T8 SEO staging (descriptions, hreflang manifest, pointer exclusion)."""

from __future__ import annotations

import importlib.util
from pathlib import Path
import sys
import unittest

SCRIPTS_DIR = Path(__file__).resolve().parent.parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))


def load_module(name: str, filename: str):
    spec = importlib.util.spec_from_file_location(name, SCRIPTS_DIR / filename)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


prepare_site = load_module("prepare_site_seo", "prepare-site.py")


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

    def test_ensure_frontmatter_description_preserves_existing_description(self) -> None:
        md = "---\ndescription: Existing custom description.\npageClass: rg-home\n---\n\n# RemGraph\n"
        self.assertEqual(prepare_site.ensure_frontmatter_description(md, "Fallback"), md)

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


if __name__ == "__main__":
    unittest.main()
