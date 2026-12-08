#!/usr/bin/env python3
"""Unit tests for scripts/verify-site-release.py (T10a / T10b release & rollback gate)."""

from __future__ import annotations

import importlib.util
import io
from pathlib import Path
import tarfile
import tempfile
import unittest
from urllib.parse import urlparse

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
SCRIPT_PATH = REPO_ROOT / "scripts" / "verify-site-release.py"

SPEC = importlib.util.spec_from_file_location("verify_site_release", SCRIPT_PATH)
assert SPEC is not None and SPEC.loader is not None
MOD = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MOD)

SAMPLE_PNG = b"\x89PNG\r\n\x1a\n" + b"\x00" * 20
SAMPLE_WEBP = b"RIFF\x18\x00\x00\x00WEBPVP8 " + b"\x00" * 16
SAMPLE_SVG = b'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"></svg>'


def _make_html(
    *,
    lang: str,
    canonical: str,
    markers: tuple[str, ...],
    noindex: bool = False,
) -> bytes:
    robots = '<meta name="robots" content="noindex">' if noindex else ""
    body_text = " ".join(markers)
    html = (
        f'<!DOCTYPE html><html lang="{lang}"><head>'
        f'<link rel="canonical" href="{canonical}">{robots}'
        f"</head><body><h1>RemGraph</h1><p>{body_text}</p></body></html>"
    )
    return html.encode("utf-8")


def _make_sitemap(origin: str) -> bytes:
    urls = "".join(f"<url><loc>{origin}{p}</loc></url>" for p in MOD.SITEMAP_REQUIRED_PATHS)
    return (
        '<?xml version="1.0" encoding="UTF-8"?>'
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">'
        f"{urls}</urlset>"
    ).encode("utf-8")


def _build_fixture_dist(root: Path, *, origin: str, mode: str) -> None:
    noindex = mode == "preview"
    for spec in MOD.LIVE_HTML_CHECKS:
        route = spec["path"]
        target = root / route.lstrip("/") / "index.html" if route.endswith("/") else root / f"{route.lstrip('/')}.html"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(
            _make_html(
                lang=spec["lang"],
                canonical=f"{origin}{route}",
                markers=spec["markers"],
                noindex=noindex,
            )
        )
    for asset in MOD.LIVE_ASSET_CHECKS:
        target = root / asset["path"].lstrip("/")
        target.parent.mkdir(parents=True, exist_ok=True)
        if asset["kind"] == "png":
            target.write_bytes(SAMPLE_PNG)
        elif asset["kind"] == "webp":
            target.write_bytes(SAMPLE_WEBP)
        else:
            target.write_bytes(SAMPLE_SVG)
    if mode == "production":
        (root / "sitemap.xml").write_bytes(_make_sitemap(origin))


def _pack_tar_gz(src_dir: Path, archive_path: Path) -> None:
    with tarfile.open(archive_path, "w:gz") as tf:
        for item in sorted(src_dir.rglob("*")):
            if item.is_file():
                tf.add(item, arcname=item.relative_to(src_dir).as_posix())


def _make_dist_fetcher(
    dist_root: Path,
    *,
    redirects: dict[str, tuple[int, str]] | None = None,
):
    redirect_map = redirects or {}

    def fetch(
        url: str,
        *,
        timeout: float = 15.0,
        follow_redirects: bool = True,
    ) -> tuple[int, dict[str, str], bytes]:
        del timeout, follow_redirects
        if url in redirect_map:
            code, location = redirect_map[url]
            return code, {"location": location}, b""
        path = urlparse(url).path or "/"
        candidate = MOD._dist_file_for_route(dist_root, path)
        if not candidate.is_file():
            return 404, {"content-type": "text/plain"}, b"not found"
        return 200, {}, candidate.read_bytes()

    return fetch


def _make_maintenance_fetcher(
    *,
    status_code: int = 503,
    cache_control: str = "no-store, max-age=0",
    retry_after: str | None = "300",
    body: bytes = b"<h1>RemGraph Maintenance</h1>",
):
    def fetch(
        url: str,
        *,
        timeout: float = 15.0,
        follow_redirects: bool = True,
    ) -> tuple[int, dict[str, str], bytes]:
        del url, timeout, follow_redirects
        headers: dict[str, str] = {"content-type": "text/html; charset=utf-8"}
        if cache_control:
            headers["cache-control"] = cache_control
        if retry_after is not None:
            headers["retry-after"] = retry_after
        return status_code, headers, body

    return fetch


class ReleaseVerificationTests(unittest.TestCase):
    def test_parse_sha256sums_handles_standard_and_binary_star_formats(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            sums = Path(tmp) / "SHA256SUMS"
            h1 = "a" * 64
            h2 = "b" * 64
            sums.write_text(f"{h1}  dist/site-prod.tar.gz\n{h2} *site-preview.tar.gz\n", encoding="utf-8")
            parsed = MOD.parse_sha256sums(sums)
            self.assertEqual(parsed, {"site-prod.tar.gz": h1, "site-preview.tar.gz": h2})

    def test_parse_sha256sums_rejects_malformed_and_conflicting_entries(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            bad = Path(tmp) / "bad.sums"
            bad.write_text("not-a-hash  file.tar.gz\n", encoding="utf-8")
            with self.assertRaises(MOD.ReleaseError):
                MOD.parse_sha256sums(bad)

            conflict = Path(tmp) / "conflict.sums"
            conflict.write_text(f"{'a' * 64}  a.tar.gz\n{'b' * 64}  a.tar.gz\n", encoding="utf-8")
            with self.assertRaises(MOD.ReleaseError):
                MOD.parse_sha256sums(conflict)

    def test_safe_extract_tar_rejects_path_traversal_and_symlinks(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            traversal_tar = root / "traversal.tar.gz"
            with tarfile.open(traversal_tar, "w:gz") as tf:
                info = tarfile.TarInfo(name="../escape.txt")
                data = b"nope"
                info.size = len(data)
                tf.addfile(info, io.BytesIO(data))
            with self.assertRaises(MOD.ReleaseError):
                MOD.safe_extract_tar(traversal_tar, root / "out1")

            symlink_tar = root / "symlink.tar.gz"
            with tarfile.open(symlink_tar, "w:gz") as tf:
                info = tarfile.TarInfo(name="link.html")
                info.type = tarfile.SYMTYPE
                info.linkname = "/etc/passwd"
                tf.addfile(info)
            with self.assertRaises(MOD.ReleaseError):
                MOD.safe_extract_tar(symlink_tar, root / "out2")

    def test_verify_archive_rejects_checksum_mismatch_before_extracting(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            archive = root / "rem-graph-site-production-abc.tar.gz"
            with tarfile.open(archive, "w:gz") as tf:
                info = tarfile.TarInfo(name="index.html")
                payload = b"hello"
                info.size = len(payload)
                tf.addfile(info, io.BytesIO(payload))
            sums = root / "SHA256SUMS"
            sums.write_text(f"{'0' * 64}  {archive.name}\n", encoding="utf-8")
            with self.assertRaisesRegex(MOD.ReleaseError, "SHA-256 mismatch"):
                MOD.verify_archive(archive, sums, "production", "https://remgraph.example")

    def test_verify_live_production_passes_with_archive_parity_and_redirects(self) -> None:
        origin = "https://remgraph.example"
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            dist_dir = root / "dist"
            _build_fixture_dist(dist_dir, origin=origin, mode="production")
            archive = root / "prod.tar.gz"
            _pack_tar_gz(dist_dir, archive)

            fetcher = _make_dist_fetcher(
                dist_dir,
                redirects={
                    "http://remgraph.example/": (301, f"{origin}/"),
                    "https://www.remgraph.example/en/docs/guide/install": (
                        308,
                        f"{origin}/en/docs/guide/install",
                    ),
                },
            )
            report = MOD.verify_live(
                origin,
                "production",
                origin,
                archive_path=archive,
                redirect_from=(
                    "http://remgraph.example/",
                    "https://www.remgraph.example/en/docs/guide/install",
                ),
                fetcher=fetcher,
            )
            self.assertTrue(report["ok"])
            self.assertTrue(report["parity_verified"])
            self.assertEqual(
                report["checked_routes"],
                len(MOD.LIVE_HTML_CHECKS) + len(MOD.LIVE_ASSET_CHECKS) + 1,
            )
            self.assertEqual(len(report["checked_redirects"]), 2)

    def test_verify_live_detects_deployed_content_drift_and_wrong_mode(self) -> None:
        origin = "https://remgraph.example"
        with tempfile.TemporaryDirectory() as tmp:
            dist_v1 = Path(tmp) / "v1"
            dist_v2 = Path(tmp) / "v2"
            _build_fixture_dist(dist_v1, origin=origin, mode="production")
            _build_fixture_dist(dist_v2, origin=origin, mode="production")
            # Simulate live serving v2 while operator expects verified v1
            (dist_v2 / "en" / "index.html").write_bytes(
                (dist_v2 / "en" / "index.html").read_bytes() + b"<!-- drifted -->"
            )
            with self.assertRaisesRegex(MOD.ReleaseError, "SHA-256 mismatch"):
                MOD.verify_live(
                    origin,
                    "production",
                    origin,
                    dist_dir=dist_v1,
                    fetcher=_make_dist_fetcher(dist_v2),
                )

            # Preview artifact served where production is expected must fail closed
            preview_dir = Path(tmp) / "preview"
            _build_fixture_dist(preview_dir, origin=origin, mode="preview")
            with self.assertRaisesRegex(MOD.ReleaseError, "robots noindex=False"):
                MOD.verify_live(
                    origin,
                    "production",
                    origin,
                    fetcher=_make_dist_fetcher(preview_dir),
                )

    def test_verify_live_preview_mode_requires_noindex_and_no_sitemap(self) -> None:
        origin = "https://remgraph.example"
        with tempfile.TemporaryDirectory() as tmp:
            preview_dir = Path(tmp) / "preview"
            _build_fixture_dist(preview_dir, origin=origin, mode="preview")
            report = MOD.verify_live(
                origin,
                "preview",
                origin,
                dist_dir=preview_dir,
                fetcher=_make_dist_fetcher(preview_dir),
            )
            self.assertTrue(report["ok"])

            # Stray sitemap.xml on preview must fail closed
            (preview_dir / "sitemap.xml").write_bytes(_make_sitemap(origin))
            with self.assertRaisesRegex(MOD.ReleaseError, "must not serve a production sitemap"):
                MOD.verify_live(
                    origin,
                    "preview",
                    origin,
                    fetcher=_make_dist_fetcher(preview_dir),
                )

    def test_verify_live_rejects_bad_redirect_target_and_corrupt_image(self) -> None:
        origin = "https://remgraph.example"
        with tempfile.TemporaryDirectory() as tmp:
            dist_dir = Path(tmp) / "dist"
            _build_fixture_dist(dist_dir, origin=origin, mode="production")
            bad_redir_fetcher = _make_dist_fetcher(
                dist_dir,
                redirects={"http://remgraph.example/": (301, "https://wrong-host.example/")},
            )
            with self.assertRaisesRegex(MOD.ReleaseError, "expected Location"):
                MOD.verify_live(
                    origin,
                    "production",
                    origin,
                    redirect_from=("http://remgraph.example/",),
                    fetcher=bad_redir_fetcher,
                )

            (dist_dir / "og" / "rem-graph-en.png").write_bytes(b"not-a-png")
            with self.assertRaisesRegex(MOD.ReleaseError, "invalid PNG signature"):
                MOD.verify_live(
                    origin,
                    "production",
                    origin,
                    fetcher=_make_dist_fetcher(dist_dir),
                )

    def test_verify_maintenance_passes_on_valid_503_and_fails_on_200_or_cacheable(self) -> None:
        report = MOD.verify_maintenance(
            "https://remgraph.example",
            fetcher=_make_maintenance_fetcher(),
        )
        self.assertTrue(report["ok"])
        self.assertEqual(report["checked_paths"], len(MOD.MAINTENANCE_CHECK_PATHS))

        with self.assertRaisesRegex(MOD.ReleaseError, "expected HTTP 503"):
            MOD.verify_maintenance(
                "https://remgraph.example",
                fetcher=_make_maintenance_fetcher(status_code=200),
            )

        with self.assertRaisesRegex(MOD.ReleaseError, "no-store"):
            MOD.verify_maintenance(
                "https://remgraph.example",
                fetcher=_make_maintenance_fetcher(cache_control="public, max-age=60"),
            )

        with self.assertRaisesRegex(MOD.ReleaseError, "Retry-After"):
            MOD.verify_maintenance(
                "https://remgraph.example",
                fetcher=_make_maintenance_fetcher(retry_after=None),
            )


if __name__ == "__main__":
    unittest.main()
