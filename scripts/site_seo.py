#!/usr/bin/env python3
"""Shared SEO constants, origin normalization, route manifest, and dist validators.

Used by both scripts/prepare-site.py and scripts/check-site-dist.py so origin
validation, Tier-2 pointer fallback rules, hreflang clusters, and OG metadata
expectations never drift between build staging and post-build verification.
"""

from __future__ import annotations

from pathlib import Path
import struct
from typing import Any
from urllib.parse import urlparse
import xml.etree.ElementTree as ET

from site_manifest import (
    ALL_TRANSLATED_PAGES,
    HAND_AUTHORED_ROUTES,
    LOCALES,
    REFERENCE_DOCS,
    TIER1_GUIDES,
    discover_marketing_pages,
    guide_source_rel,
    guide_url,
    hand_url,
    marketing_url,
)

DEFAULT_SITE_ORIGIN = "https://remgraph.example"

OG_LOCALES: dict[str, str] = {
    "zh": "zh_CN",
    "en": "en_US",
    "vi": "vi_VN",
}

LANG_TO_OG_LOCALE: dict[str, str] = {
    LOCALES[loc]["lang"]: og_loc for loc, og_loc in OG_LOCALES.items()
}

FORBIDDEN_ORIGIN_HOSTS: tuple[str, ...] = ("firlab.app", "sunerpy.github.io")


def normalize_site_origin(raw_origin: str, mode: str) -> str:
    """Validate and normalize SITE_ORIGIN to match WHATWG URL.origin semantics."""
    candidate = raw_origin.strip().rstrip("/")
    parsed = urlparse(candidate)
    if parsed.scheme != "https" or not parsed.netloc:
        raise ValueError(f"invalid site origin {raw_origin!r}: expected https://<host>")
    if parsed.username is not None or parsed.password is not None:
        raise ValueError(f"invalid site origin {raw_origin!r}: must not include credentials")
    if parsed.path not in {"", "/"} or parsed.query or parsed.fragment:
        raise ValueError(f"invalid site origin {raw_origin!r}: must not contain path, query, or fragment")

    host = (parsed.hostname or "").lower()
    if not host:
        raise ValueError(f"invalid site origin {raw_origin!r}: missing hostname")
    try:
        port = parsed.port
    except ValueError as exc:
        raise ValueError(f"invalid site origin {raw_origin!r}: invalid port") from exc

    for banned in FORBIDDEN_ORIGIN_HOSTS:
        if host == banned or host.endswith(f".{banned}"):
            raise ValueError(f"invalid site origin {raw_origin!r}: upstream host {banned!r} is forbidden")
    if mode == "production":
        if (
            host in {"localhost", "127.0.0.1", "::1", "0.0.0.0"}
            or host.endswith(".local")
            or host.startswith("preview.")
            or ".preview." in host
            or "-preview." in host
        ):
            raise ValueError(f"invalid production site origin {raw_origin!r}: preview/local host is forbidden")

    host_part = f"[{host}]" if ":" in host else host
    port_part = "" if port is None or port == 443 else f":{port}"
    return f"https://{host_part}{port_part}"


def read_png_dimensions(path: Path) -> tuple[int, int] | None:
    """Read (width, height) from a PNG IHDR chunk without external dependencies."""
    try:
        header = path.read_bytes()[:24]
    except OSError:
        return None
    if len(header) < 24 or header[:8] != b"\x89PNG\r\n\x1a\n" or header[12:16] != b"IHDR":
        return None
    width, height = struct.unpack(">II", header[16:24])
    return width, height


def build_route_seo_manifest(staged_pages: list[dict[str, object]]) -> dict[str, object]:
    """Compute canonical, translated hreflang alternates (excluding pointers), and x-default."""
    translated_by_group: dict[str, dict[str, str]] = {}
    for entry in staged_pages:
        if entry["pointer"]:
            continue
        group = str(entry["group"])
        locale = str(entry["locale"])
        url = str(entry["url"])
        lang = LOCALES[locale]["lang"]
        translated_by_group.setdefault(group, {})[lang] = url

    routes: dict[str, dict[str, object]] = {}
    for entry in staged_pages:
        url = str(entry["url"])
        locale = str(entry["locale"])
        group = str(entry["group"])
        is_pointer = bool(entry["pointer"])
        group_map = translated_by_group.get(group, {})
        if not is_pointer and len(group_map) >= 2:
            alternates = {
                LOCALES[loc]["lang"]: group_map[LOCALES[loc]["lang"]]
                for loc in LOCALES
                if LOCALES[loc]["lang"] in group_map
            }
            x_default: str | None = alternates.get("en") or next(iter(alternates.values()))
        else:
            alternates = {}
            x_default = None

        routes[url] = {
            "locale": locale,
            "lang": LOCALES[locale]["lang"],
            "ogLocale": OG_LOCALES[locale],
            "pointer": is_pointer,
            "alternates": alternates,
            "xDefault": x_default,
        }

    return {
        "xDefaultDecision": "en",
        "routes": routes,
    }


def expected_routes_for_repo(repo_root: Path | None = None) -> list[tuple[str, str, str]]:
    """Return list of (url, locale_key, kind), detecting optional Tier-2 VI pointer fallbacks."""
    routes: list[tuple[str, str, str]] = []
    for locale in LOCALES:
        for route_rel in HAND_AUTHORED_ROUTES:
            kind = "home" if route_rel == "index.md" else "docs-index"
            routes.append((hand_url(locale, route_rel), locale, kind))
        for page_rel in ALL_TRANSLATED_PAGES:
            is_tier2_fallback = (
                repo_root is not None
                and locale == "vi"
                and page_rel not in TIER1_GUIDES
                and not (repo_root / guide_source_rel("vi", page_rel)).is_file()
            )
            if is_tier2_fallback:
                kind = f"tier2-pointer:{page_rel}:{guide_url('en', page_rel)}"
            else:
                kind = f"guide:{page_rel}"
            routes.append((guide_url(locale, page_rel), locale, kind))
        for ref in REFERENCE_DOCS:
            kind = f"ref-en:{ref.slug}" if locale == "en" else f"ref-pointer:{ref.slug}:{ref.en_url}"
            routes.append((ref.locale_url(locale), locale, kind))
    for locale, slug in discover_marketing_pages(repo_root):
        routes.append((marketing_url(locale, slug), locale, f"marketing:{slug}"))
    return routes


def is_pointer_kind(kind: str) -> bool:
    return kind.startswith(("ref-pointer:", "tier2-pointer:"))


def route_group_for_kind(url: str, locale: str, kind: str) -> str:
    if kind == "home":
        return "/"
    if kind == "docs-index":
        return "/docs/"
    prefix = LOCALES[locale]["prefix"]
    suffix = url[len(prefix) :] if prefix else url
    return suffix if suffix.startswith("/") else "/" + suffix


def build_expected_seo_map(routes: list[tuple[str, str, str]]) -> dict[str, dict[str, Any]]:
    """Derive the authoritative per-route SEO expectations from expected routes."""
    staged = [
        {
            "url": url,
            "locale": locale,
            "group": route_group_for_kind(url, locale, kind),
            "pointer": is_pointer_kind(kind),
        }
        for url, locale, kind in routes
    ]
    manifest = build_route_seo_manifest(staged)
    return manifest["routes"]  # type: ignore[return-value]


def route_expected_hreflang(route_meta: dict[str, Any]) -> dict[str, str]:
    """Return expected hreflang -> path map (including x-default when present)."""
    alts: dict[str, str] = dict(route_meta.get("alternates", {}))
    x_default = route_meta.get("xDefault")
    if alts and x_default:
        alts["x-default"] = str(x_default)
    return alts


def verify_page_seo(
    url: str,
    locale: str,
    kind: str,
    page: Any,
    site_origin: str,
    route_meta: dict[str, Any],
) -> list[str]:
    """Verify <title>, description, canonical, hreflang, OG, and Twitter metadata for one page."""
    errors: list[str] = []

    if not page.page_title or "<" in page.page_title or ">" in page.page_title:
        errors.append(f"{url}: invalid or empty <title>: {page.page_title!r}")
    if not page.description:
        errors.append(f"{url}: missing non-empty <meta name='description'>")

    expected_canonical = f"{site_origin}{url}"
    if page.canonical_links != [expected_canonical]:
        errors.append(f"{url}: canonical={page.canonical_links!r}, expected [{expected_canonical!r}]")

    expected_og_locale = OG_LOCALES[locale]
    expected_og_image = f"{site_origin}/og/rem-graph-{locale}.png"
    expected_og_type = "website" if kind == "home" else "article"
    if page.og_meta.get("og:locale") != [expected_og_locale]:
        errors.append(f"{url}: og:locale={page.og_meta.get('og:locale')!r}, expected [{expected_og_locale!r}]")
    if page.og_meta.get("og:url") != [expected_canonical]:
        errors.append(f"{url}: og:url={page.og_meta.get('og:url')!r}, expected [{expected_canonical!r}]")
    if page.og_meta.get("og:type") != [expected_og_type]:
        errors.append(f"{url}: og:type={page.og_meta.get('og:type')!r}, expected [{expected_og_type!r}]")
    if page.og_meta.get("og:site_name") != ["RemGraph"]:
        errors.append(f"{url}: og:site_name={page.og_meta.get('og:site_name')!r}, expected ['RemGraph']")
    og_titles = page.og_meta.get("og:title", [])
    if len(og_titles) != 1 or not og_titles[0] or "<" in og_titles[0]:
        errors.append(f"{url}: invalid og:title={og_titles!r}")
    if len(page.og_meta.get("og:description", [])) != 1:
        errors.append(f"{url}: missing or duplicate og:description={page.og_meta.get('og:description')!r}")
    if page.og_meta.get("og:image") != [expected_og_image]:
        errors.append(f"{url}: og:image={page.og_meta.get('og:image')!r}, expected [{expected_og_image!r}]")
    if page.og_meta.get("og:image:width") != ["1200"] or page.og_meta.get("og:image:height") != ["630"]:
        errors.append(
            f"{url}: og:image dimensions={page.og_meta.get('og:image:width')}x{page.og_meta.get('og:image:height')}, expected 1200x630"
        )
    if not page.og_meta.get("og:image:alt"):
        errors.append(f"{url}: missing og:image:alt")
    if page.twitter_meta.get("twitter:card") != ["summary_large_image"]:
        errors.append(f"{url}: missing twitter:card='summary_large_image'")
    if page.twitter_meta.get("twitter:image") != [expected_og_image]:
        errors.append(
            f"{url}: twitter:image={page.twitter_meta.get('twitter:image')!r}, expected [{expected_og_image!r}]"
        )

    expected_alts = route_expected_hreflang(route_meta)
    expected_hreflang_map = {k: [f"{site_origin}{v}"] for k, v in expected_alts.items()}
    if page.hreflang_links != expected_hreflang_map:
        errors.append(f"{url}: hreflang={page.hreflang_links!r}, expected {expected_hreflang_map!r}")

    alt_langs = route_meta.get("alternates", {})
    expected_og_alt_locales = sorted(
        LANG_TO_OG_LOCALE[lang]
        for lang in alt_langs
        if lang in LANG_TO_OG_LOCALE and LANG_TO_OG_LOCALE[lang] != expected_og_locale
    )
    actual_og_alt_locales = sorted(page.og_meta.get("og:locale:alternate", []))
    if actual_og_alt_locales != expected_og_alt_locales:
        errors.append(
            f"{url}: og:locale:alternate={actual_og_alt_locales!r}, expected {expected_og_alt_locales!r}"
        )

    return errors


def verify_og_assets(dist: Path) -> list[str]:
    """Verify localized 1200x630 Open Graph PNG assets exist in dist/og/."""
    errors: list[str] = []
    for loc in LOCALES:
        og_asset = dist / "og" / f"rem-graph-{loc}.png"
        dims = read_png_dimensions(og_asset)
        if dims != (1200, 630):
            errors.append(
                f"invalid or missing OG image {og_asset.relative_to(dist).as_posix()}: dimensions={dims!r}, expected (1200, 630)"
            )
    return errors


def verify_sitemap(
    dist: Path,
    mode: str,
    site_origin: str,
    routes: list[tuple[str, str, str]],
    seo_map: dict[str, dict[str, Any]],
) -> list[str]:
    """Verify sitemap.xml is absent in preview and matches exact indexable routes in production."""
    errors: list[str] = []
    sitemap_path = dist / "sitemap.xml"
    if mode == "preview":
        if sitemap_path.exists():
            errors.append("preview dist must not emit sitemap.xml")
        return errors

    if not sitemap_path.is_file():
        errors.append("production dist missing sitemap.xml")
        return errors

    try:
        sitemap_root = ET.fromstring(sitemap_path.read_text(encoding="utf-8"))
    except ET.ParseError as exc:
        errors.append(f"production sitemap.xml is not valid XML: {exc}")
        return errors

    sm_ns = {
        "sm": "http://www.sitemaps.org/schemas/sitemap/0.9",
        "xhtml": "http://www.w3.org/1999/xhtml",
    }
    expected_sitemap: dict[str, dict[str, str]] = {}
    for url, _, _ in routes:
        meta = seo_map[url]
        if meta["pointer"]:
            continue
        alts = route_expected_hreflang(meta)
        expected_sitemap[f"{site_origin}{url}"] = {k: f"{site_origin}{v}" for k, v in alts.items()}

    seen_locs: dict[str, dict[str, str]] = {}
    for url_elem in sitemap_root.findall("sm:url", sm_ns):
        loc = (url_elem.findtext("sm:loc", default="", namespaces=sm_ns)).strip()
        if not loc:
            errors.append("sitemap.xml contains <url> entry with empty <loc>")
            continue
        if loc in seen_locs:
            errors.append(f"sitemap.xml contains duplicate <loc>: {loc}")
            continue
        if not loc.startswith(site_origin):
            errors.append(f"sitemap.xml <loc> {loc!r} does not match configured origin {site_origin!r}")
        links: dict[str, str] = {}
        for link_elem in url_elem.findall("xhtml:link", sm_ns):
            if link_elem.attrib.get("rel") == "alternate":
                hlang = link_elem.attrib.get("hreflang", "").strip()
                href = link_elem.attrib.get("href", "").strip()
                if hlang in links:
                    errors.append(f"sitemap.xml {loc}: duplicate xhtml:link hreflang={hlang!r}")
                links[hlang] = href
        seen_locs[loc] = links

    missing_locs = sorted(set(expected_sitemap.keys()) - set(seen_locs.keys()))
    extra_locs = sorted(set(seen_locs.keys()) - set(expected_sitemap.keys()))
    if missing_locs:
        errors.append(f"sitemap.xml missing indexable URL(s): {missing_locs[:10]}")
    if extra_locs:
        errors.append(f"sitemap.xml contains unexpected/pointer URL(s): {extra_locs[:10]}")
    for loc, expected_links in expected_sitemap.items():
        if loc in seen_locs and seen_locs[loc] != expected_links:
            errors.append(f"sitemap.xml {loc}: xhtml:link={seen_locs[loc]!r}, expected {expected_links!r}")

    return errors
