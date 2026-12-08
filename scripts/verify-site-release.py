#!/usr/bin/env python3
"""Fail-closed release verification CLI for the standalone RemGraph website (T10a / T10b).

Subcommands:
  verify-archive      Verify archive SHA-256 against SHA256SUMS, extract safely,
                      run baseline + full dist checks, and emit a deterministic
                      content manifest SHA-256.
  verify-live         Verify live preview/production URLs directly (3 homes,
                      3 docs indexes, install, CLI, MCP, images, sitemap),
                      canonical/robots metadata, optional byte-for-byte parity
                      against a verified dist or archive, and HTTP/alias redirects.
  verify-maintenance  Verify Launch #1 emergency maintenance / take-down contract
                      (HTTP 503, Cache-Control: no-store, Retry-After, non-empty body).
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile
from typing import Any, Callable
from urllib.error import HTTPError, URLError
from urllib.parse import urljoin, urlparse
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener
import xml.etree.ElementTree as ET

SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

from site_seo import DEFAULT_SITE_ORIGIN, normalize_site_origin  # noqa: E402

SHA256_LINE_RE = re.compile(r"^([0-9a-fA-F]{64})\s+[\*\s]?(.+?)\s*$")

LIVE_HTML_CHECKS: tuple[dict[str, Any], ...] = (
    {"path": "/", "lang": "zh-CN", "markers": ("RemGraph", "install.sh")},
    {"path": "/en/", "lang": "en", "markers": ("RemGraph", "install.sh")},
    {"path": "/vi/", "lang": "vi", "markers": ("RemGraph", "install.sh")},
    {"path": "/docs/", "lang": "zh-CN", "markers": ("RemGraph", "/docs/guide/install")},
    {"path": "/en/docs/", "lang": "en", "markers": ("RemGraph", "/en/docs/guide/install")},
    {"path": "/vi/docs/", "lang": "vi", "markers": ("RemGraph", "/vi/docs/guide/install")},
    {"path": "/en/docs/guide/install", "lang": "en", "markers": ("install.sh", "install.ps1", "cargo install")},
    {"path": "/en/docs/reference/cli", "lang": "en", "markers": ("full-subcommand-table", "rem-graph")},
    {"path": "/en/docs/reference/mcp", "lang": "en", "markers": ("quick-register", "rem_graph_")},
)

LIVE_ASSET_CHECKS: tuple[dict[str, str], ...] = (
    {"path": "/rem-graph-logo.svg", "kind": "svg"},
    {"path": "/og/rem-graph-zh.png", "kind": "png"},
    {"path": "/og/rem-graph-en.png", "kind": "png"},
    {"path": "/og/rem-graph-vi.png", "kind": "png"},
    {"path": "/screens/viewer-home-light.webp", "kind": "webp"},
    {"path": "/screens/viewer-home-dark.webp", "kind": "webp"},
    {"path": "/media/usecase-demo-light-poster.webp", "kind": "webp"},
    {"path": "/media/usecase-demo-dark-poster.webp", "kind": "webp"},
)

MAINTENANCE_CHECK_PATHS: tuple[str, ...] = (
    "/",
    "/en/",
    "/vi/",
    "/en/docs/guide/install",
    "/en/docs/reference/cli",
)

SITEMAP_REQUIRED_PATHS: tuple[str, ...] = (
    "/",
    "/en/",
    "/vi/",
    "/docs/",
    "/en/docs/",
    "/vi/docs/",
    "/en/docs/guide/install",
    "/en/docs/reference/cli",
    "/en/docs/reference/mcp",
)


class ReleaseError(RuntimeError):
    """Raised when a release verification invariant fails."""


class _NoRedirectHandler(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


class _HtmlMetaParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.lang: str | None = None
        self.canonicals: list[str] = []
        self.robots: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        attr_map = {k.lower(): (v or "") for k, v in attrs}
        tag_lower = tag.lower()
        if tag_lower == "html" and self.lang is None:
            self.lang = attr_map.get("lang") or None
        elif tag_lower == "link":
            rels = {token.lower() for token in attr_map.get("rel", "").split()}
            if "canonical" in rels and attr_map.get("href"):
                self.canonicals.append(attr_map["href"])
        elif tag_lower == "meta" and attr_map.get("name", "").lower() == "robots":
            self.robots.append(attr_map.get("content", ""))


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while True:
            chunk = handle.read(65536)
            if not chunk:
                break
            digest.update(chunk)
    return digest.hexdigest()


def compute_dist_manifest_sha256(dist_dir: Path) -> tuple[str, int]:
    """Return deterministic (sha256, file_count) over sorted relative file hashes."""
    root = dist_dir.resolve()
    if not root.is_dir():
        raise ReleaseError(f"dist directory not found: {dist_dir}")
    files = sorted(p for p in root.rglob("*") if p.is_file())
    if not files:
        raise ReleaseError(f"dist directory is empty: {dist_dir}")
    digest = hashlib.sha256()
    for path in files:
        rel = path.relative_to(root).as_posix()
        file_hash = sha256_file(path)
        digest.update(f"{file_hash}  {rel}\n".encode("utf-8"))
    return digest.hexdigest(), len(files)


def parse_sha256sums(sums_path: Path) -> dict[str, str]:
    """Parse standard sha256sum / shasum -a 256 files keyed by normalized filename."""
    if not sums_path.is_file():
        raise ReleaseError(f"checksum file not found: {sums_path}")
    entries: dict[str, str] = {}
    for lineno, raw_line in enumerate(sums_path.read_text(encoding="utf-8").splitlines(), start=1):
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        match = SHA256_LINE_RE.match(line)
        if not match:
            raise ReleaseError(f"invalid SHA256SUMS line {lineno}: {raw_line!r}")
        checksum = match.group(1).lower()
        name = Path(match.group(2).strip()).name
        if name in entries and entries[name] != checksum:
            raise ReleaseError(f"conflicting SHA256SUMS entries for {name!r}")
        entries[name] = checksum
    if not entries:
        raise ReleaseError(f"checksum file contains no entries: {sums_path}")
    return entries


def safe_extract_tar(archive_path: Path, dest_dir: Path) -> int:
    """Extract a .tar.gz archive safely, rejecting path traversal and non-regular files."""
    dest_root = dest_dir.resolve()
    extracted_files = 0
    try:
        with tarfile.open(archive_path, mode="r:*") as tf:
            for member in tf.getmembers():
                if member.issym() or member.islnk() or not (member.isfile() or member.isdir()):
                    raise ReleaseError(
                        f"archive contains unsupported entry type {member.name!r} (only regular files and dirs allowed)"
                    )
                if member.name.startswith("/") or "\\" in member.name:
                    raise ReleaseError(f"archive contains unsafe path {member.name!r}")
                target = (dest_root / member.name).resolve()
                try:
                    target.relative_to(dest_root)
                except ValueError as exc:
                    raise ReleaseError(f"archive path escapes extraction root: {member.name!r}") from exc
                if member.isdir():
                    target.mkdir(parents=True, exist_ok=True)
                else:
                    target.parent.mkdir(parents=True, exist_ok=True)
                    src = tf.extractfile(member)
                    if src is None:
                        raise ReleaseError(f"cannot read archive member {member.name!r}")
                    with src, target.open("wb") as out:
                        while True:
                            chunk = src.read(65536)
                            if not chunk:
                                break
                            out.write(chunk)
                    extracted_files += 1
    except tarfile.TarError as exc:
        raise ReleaseError(f"invalid tar archive {archive_path}: {exc}") from exc
    if extracted_files == 0:
        raise ReleaseError(f"archive extracted zero files: {archive_path}")
    return extracted_files


def _dist_file_for_route(dist_dir: Path, route_path: str) -> Path:
    trimmed = route_path.lstrip("/")
    if route_path.endswith("/"):
        return dist_dir / trimmed / "index.html"
    direct = dist_dir / trimmed
    if direct.is_file():
        return direct
    return dist_dir / f"{trimmed}.html"


def _http_fetch(
    url: str,
    *,
    timeout: float = 15.0,
    follow_redirects: bool = True,
) -> tuple[int, dict[str, str], bytes]:
    req = Request(
        url,
        headers={
            "User-Agent": "rem-graph-release-verifier/1.0",
            "Accept-Encoding": "gzip, identity",
        },
    )
    handlers: list[Any] = []
    if (urlparse(url).hostname or "").lower() in {"127.0.0.1", "localhost", "::1"}:
        handlers.append(ProxyHandler({}))
    if not follow_redirects:
        handlers.append(_NoRedirectHandler())
    opener = build_opener(*handlers)
    try:
        with opener.open(req, timeout=timeout) as resp:
            status = resp.status
            headers = {k.lower(): v for k, v in resp.headers.items()}
            body = resp.read()
    except HTTPError as err:
        status = err.code
        headers = {k.lower(): v for k, v in err.headers.items()}
        body = err.read()
    except URLError as exc:
        raise ReleaseError(f"HTTP request failed for {url}: {exc}") from exc

    if headers.get("content-encoding", "").lower() == "gzip" and body:
        try:
            body = gzip.decompress(body)
        except OSError as exc:
            raise ReleaseError(f"failed to gunzip response for {url}: {exc}") from exc
    return status, headers, body


def _verify_asset_magic(path: str, kind: str, body: bytes) -> None:
    if not body:
        raise ReleaseError(f"{path}: empty asset response")
    if kind == "png":
        if not body.startswith(b"\x89PNG\r\n\x1a\n"):
            raise ReleaseError(f"{path}: invalid PNG signature")
    elif kind == "webp":
        if len(body) < 12 or body[:4] != b"RIFF" or body[8:12] != b"WEBP":
            raise ReleaseError(f"{path}: invalid WebP signature")
    elif kind == "svg":
        text = body.decode("utf-8", errors="replace")
        if "<svg" not in text.lower():
            raise ReleaseError(f"{path}: invalid SVG content")
    else:
        raise ReleaseError(f"{path}: unsupported asset kind {kind!r}")


def verify_archive(
    archive_path: Path,
    sums_path: Path,
    mode: str,
    origin: str,
    *,
    expected_manifest_sha: str | None = None,
) -> dict[str, Any]:
    """Verify archive checksum, extract safely, and run full baseline + dist checks."""
    normalized_origin = normalize_site_origin(origin, mode)
    if not archive_path.is_file():
        raise ReleaseError(f"archive not found: {archive_path}")

    sums = parse_sha256sums(sums_path)
    expected_archive_sha = sums.get(archive_path.name)
    if expected_archive_sha is None:
        raise ReleaseError(f"{archive_path.name!r} not listed in {sums_path}")

    actual_archive_sha = sha256_file(archive_path)
    if actual_archive_sha != expected_archive_sha:
        raise ReleaseError(
            f"SHA-256 mismatch for {archive_path.name}: expected {expected_archive_sha}, got {actual_archive_sha}"
        )

    with tempfile.TemporaryDirectory(prefix="rem-graph-release-") as tmp:
        extracted_dir = Path(tmp) / "dist"
        extracted_dir.mkdir(parents=True, exist_ok=True)
        safe_extract_tar(archive_path, extracted_dir)

        manifest_sha, file_count = compute_dist_manifest_sha256(extracted_dir)
        if expected_manifest_sha and manifest_sha != expected_manifest_sha.lower():
            raise ReleaseError(
                f"dist manifest SHA-256 mismatch: expected {expected_manifest_sha.lower()}, got {manifest_sha}"
            )

        baseline_cmd = [
            sys.executable,
            str(SCRIPTS_DIR / "check-site-baseline.py"),
            str(extracted_dir),
            mode,
        ]
        dist_cmd = [
            sys.executable,
            str(SCRIPTS_DIR / "check-site-dist.py"),
            str(extracted_dir),
            mode,
        ]
        if mode == "production":
            dist_cmd.extend(["--origin", normalized_origin])

        for cmd in (baseline_cmd, dist_cmd):
            proc = subprocess.run(cmd, capture_output=True, text=True)
            if proc.returncode != 0:
                detail = (proc.stderr or proc.stdout).strip()
                raise ReleaseError(f"{Path(cmd[1]).name} failed ({mode}): {detail}")

    return {
        "ok": True,
        "archive": archive_path.name,
        "archive_sha256": actual_archive_sha,
        "manifest_sha256": manifest_sha,
        "file_count": file_count,
        "mode": mode,
        "origin": normalized_origin,
    }


def _verify_live_against_dir(
    base_url: str,
    mode: str,
    normalized_origin: str,
    reference_dir: Path | None,
    redirect_from: tuple[str, ...],
    timeout: float,
    fetcher: Callable[..., tuple[int, dict[str, str], bytes]] = _http_fetch,
) -> dict[str, Any]:
    base = base_url.rstrip("/")
    errors: list[str] = []
    checked_routes: list[str] = []

    def check_parity(route_path: str, live_body: bytes) -> None:
        if reference_dir is None:
            return
        expected_file = _dist_file_for_route(reference_dir, route_path)
        if not expected_file.is_file():
            errors.append(f"{route_path}: reference artifact missing file {expected_file}")
            return
        expected_sha = sha256_file(expected_file)
        live_sha = sha256_bytes(live_body)
        if live_sha != expected_sha:
            errors.append(
                f"{route_path}: deployed content SHA-256 mismatch (live={live_sha[:12]}, artifact={expected_sha[:12]})"
            )

    # 1. HTML pages (3 homes, 3 docs indexes, install, CLI, MCP)
    for spec in LIVE_HTML_CHECKS:
        route_path = spec["path"]
        url = f"{base}{route_path}"
        status, _headers, body = fetcher(url, timeout=timeout)
        checked_routes.append(route_path)
        if status != 200:
            errors.append(f"{route_path}: expected HTTP 200, got {status}")
            continue

        html = body.decode("utf-8", errors="replace")
        parser = _HtmlMetaParser()
        parser.feed(html)

        if parser.lang != spec["lang"]:
            errors.append(f"{route_path}: expected <html lang={spec['lang']!r}>, got {parser.lang!r}")

        expected_canonical = f"{normalized_origin}{route_path}"
        if parser.canonicals != [expected_canonical]:
            errors.append(
                f"{route_path}: expected canonical [{expected_canonical!r}], got {parser.canonicals!r}"
            )

        has_noindex = any("noindex" in token.lower() for token in parser.robots)
        expect_noindex = mode == "preview"
        if has_noindex != expect_noindex:
            errors.append(
                f"{route_path}: expected robots noindex={expect_noindex}, got robots={parser.robots!r}"
            )

        for marker in spec["markers"]:
            if marker not in html:
                errors.append(f"{route_path}: missing expected content marker {marker!r}")

        check_parity(route_path, body)

    # 2. Key images (logo, localized OG cards, light/dark screens & hero posters)
    for asset in LIVE_ASSET_CHECKS:
        route_path = asset["path"]
        url = f"{base}{route_path}"
        status, _headers, body = fetcher(url, timeout=timeout)
        checked_routes.append(route_path)
        if status != 200:
            errors.append(f"{route_path}: expected HTTP 200, got {status}")
            continue
        try:
            _verify_asset_magic(route_path, asset["kind"], body)
        except ReleaseError as exc:
            errors.append(str(exc))
        check_parity(route_path, body)

    # 3. Sitemap
    sitemap_url = f"{base}/sitemap.xml"
    status, _headers, body = fetcher(sitemap_url, timeout=timeout)
    checked_routes.append("/sitemap.xml")
    if mode == "production":
        if status != 200:
            errors.append(f"/sitemap.xml: expected HTTP 200 in production, got {status}")
        else:
            try:
                root = ET.fromstring(body)
            except ET.ParseError as exc:
                errors.append(f"/sitemap.xml: invalid XML ({exc})")
            else:
                locs = {
                    (elem.text or "").strip()
                    for elem in root.iter()
                    if elem.tag.endswith("loc") and elem.text
                }
                for req_path in SITEMAP_REQUIRED_PATHS:
                    expected_loc = f"{normalized_origin}{req_path}"
                    if expected_loc not in locs:
                        errors.append(f"/sitemap.xml: missing required URL {expected_loc}")
                for loc in sorted(locs):
                    if not loc.startswith(f"{normalized_origin}/"):
                        errors.append(f"/sitemap.xml: unexpected origin URL {loc}")
                    if "firlab.app" in loc or "preview." in loc:
                        errors.append(f"/sitemap.xml: forbidden host in URL {loc}")
            check_parity("/sitemap.xml", body)
    else:
        if status == 200:
            errors.append("/sitemap.xml: preview mode must not serve a production sitemap.xml")

    # 4. Optional HTTP -> HTTPS or alias -> canonical redirects
    checked_redirects: list[dict[str, str | int]] = []
    for raw_redirect_url in redirect_from:
        parsed_src = urlparse(raw_redirect_url)
        expected_path = parsed_src.path or "/"
        expected_target = f"{normalized_origin}{expected_path}"
        if parsed_src.query:
            expected_target = f"{expected_target}?{parsed_src.query}"

        status, headers, _body = fetcher(raw_redirect_url, timeout=timeout, follow_redirects=False)
        location = headers.get("location", "")
        resolved_location = urljoin(raw_redirect_url, location) if location else ""
        checked_redirects.append(
            {"from": raw_redirect_url, "status": status, "location": resolved_location}
        )
        if status not in {301, 308}:
            errors.append(f"redirect {raw_redirect_url}: expected HTTP 301/308, got {status}")
        elif resolved_location != expected_target:
            errors.append(
                f"redirect {raw_redirect_url}: expected Location {expected_target!r}, got {resolved_location!r}"
            )

    if errors:
        raise ReleaseError("live verification failed:\n- " + "\n- ".join(errors))

    manifest_sha: str | None = None
    if reference_dir is not None:
        manifest_sha, _ = compute_dist_manifest_sha256(reference_dir)

    return {
        "ok": True,
        "base_url": base,
        "mode": mode,
        "origin": normalized_origin,
        "checked_routes": len(checked_routes),
        "checked_redirects": checked_redirects,
        "parity_verified": reference_dir is not None,
        "reference_manifest_sha256": manifest_sha,
    }


def verify_live(
    base_url: str,
    mode: str,
    origin: str,
    *,
    dist_dir: Path | None = None,
    archive_path: Path | None = None,
    redirect_from: tuple[str, ...] = (),
    timeout: float = 15.0,
    fetcher: Callable[..., tuple[int, dict[str, str], bytes]] = _http_fetch,
) -> dict[str, Any]:
    """Verify live site endpoints, metadata, optional byte parity, and redirects."""
    if dist_dir is not None and archive_path is not None:
        raise ReleaseError("pass at most one of --dist or --archive")
    normalized_origin = normalize_site_origin(origin, mode)

    if archive_path is not None:
        with tempfile.TemporaryDirectory(prefix="rem-graph-live-ref-") as tmp:
            extracted = Path(tmp) / "dist"
            extracted.mkdir(parents=True, exist_ok=True)
            safe_extract_tar(archive_path, extracted)
            return _verify_live_against_dir(
                base_url, mode, normalized_origin, extracted, redirect_from, timeout, fetcher=fetcher
            )

    return _verify_live_against_dir(
        base_url, mode, normalized_origin, dist_dir, redirect_from, timeout, fetcher=fetcher
    )


def verify_maintenance(
    base_url: str,
    *,
    paths: tuple[str, ...] = MAINTENANCE_CHECK_PATHS,
    require_retry_after: bool = True,
    timeout: float = 15.0,
    fetcher: Callable[..., tuple[int, dict[str, str], bytes]] = _http_fetch,
) -> dict[str, Any]:
    """Verify Launch #1 emergency maintenance mode returns HTTP 503 with no-store."""
    base = base_url.rstrip("/")
    errors: list[str] = []
    results: list[dict[str, Any]] = []

    for route_path in paths:
        url = f"{base}{route_path}"
        status, headers, body = fetcher(url, timeout=timeout, follow_redirects=False)
        cache_control = headers.get("cache-control", "")
        retry_after = headers.get("retry-after", "")
        results.append(
            {
                "path": route_path,
                "status": status,
                "cache_control": cache_control,
                "retry_after": retry_after,
                "bytes": len(body),
            }
        )
        if status != 503:
            errors.append(f"{route_path}: expected HTTP 503 maintenance status, got {status}")
        if "no-store" not in cache_control.lower():
            errors.append(
                f"{route_path}: expected Cache-Control containing 'no-store', got {cache_control!r}"
            )
        if require_retry_after and not retry_after.strip():
            errors.append(f"{route_path}: missing Retry-After header on HTTP 503 response")
        if not body.strip():
            errors.append(f"{route_path}: maintenance HTTP 503 body is empty")

    if errors:
        raise ReleaseError("maintenance verification failed:\n- " + "\n- ".join(errors))

    return {
        "ok": True,
        "base_url": base,
        "checked_paths": len(paths),
        "results": results,
    }


def _build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)

    p_arch = sub.add_parser("verify-archive", help="Verify archive SHA-256 and full dist invariants")
    p_arch.add_argument("--archive", type=Path, required=True)
    p_arch.add_argument("--sums", type=Path, required=True)
    p_arch.add_argument("--mode", choices=("preview", "production"), default="production")
    p_arch.add_argument("--origin", default=DEFAULT_SITE_ORIGIN)
    p_arch.add_argument("--expected-manifest-sha", default=None)
    p_arch.add_argument("--json", action="store_true", dest="as_json")

    p_live = sub.add_parser("verify-live", help="Verify live preview/production endpoints and parity")
    p_live.add_argument("--base-url", required=True)
    p_live.add_argument("--mode", choices=("preview", "production"), default="production")
    p_live.add_argument("--origin", default=DEFAULT_SITE_ORIGIN)
    p_live.add_argument("--dist", type=Path, default=None)
    p_live.add_argument("--archive", type=Path, default=None)
    p_live.add_argument("--check-redirect-from", action="append", default=[])
    p_live.add_argument("--timeout", type=float, default=15.0)
    p_live.add_argument("--json", action="store_true", dest="as_json")

    p_maint = sub.add_parser(
        "verify-maintenance",
        help="Verify Launch #1 emergency HTTP 503 maintenance response",
    )
    p_maint.add_argument("--base-url", required=True)
    p_maint.add_argument("--no-require-retry-after", action="store_true")
    p_maint.add_argument("--timeout", type=float, default=15.0)
    p_maint.add_argument("--json", action="store_true", dest="as_json")

    return parser


def main(argv: list[str] | None = None) -> int:
    args = _build_parser().parse_args(argv)
    try:
        if args.command == "verify-archive":
            report = verify_archive(
                args.archive,
                args.sums,
                args.mode,
                args.origin,
                expected_manifest_sha=args.expected_manifest_sha,
            )
        elif args.command == "verify-live":
            report = verify_live(
                args.base_url,
                args.mode,
                args.origin,
                dist_dir=args.dist,
                archive_path=args.archive,
                redirect_from=tuple(args.check_redirect_from),
                timeout=args.timeout,
            )
        else:
            report = verify_maintenance(
                args.base_url,
                require_retry_after=not args.no_require_retry_after,
                timeout=args.timeout,
            )
    except (ReleaseError, ValueError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    if args.as_json:
        print(json.dumps(report, indent=2, sort_keys=True))
    else:
        print(f"OK ({args.command}): {json.dumps(report, sort_keys=True)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
