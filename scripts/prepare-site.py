#!/usr/bin/env python3
"""Stage the independent RemGraph VitePress source tree into .site-stage/.

Single-source pipeline:
- Hand-authored homes and docs indexes live in src/
- Guides and info pages live in docs/site/ (ZH), docs/site/en/ (EN), docs/site/vi/ (VI)
- Canonical English reference pages live in docs/*.md (14 files)
- Static public assets live in docs/site/public/

All relative Markdown links are resolved from their real source file path and
rewritten to same-origin site URLs (preserving query/fragment) or to the
RemGraph repository on GitHub for unpublished maintainer documents.
"""

from __future__ import annotations

import re
import shutil
import sys
from pathlib import Path
from urllib.parse import unquote

from site_manifest import (
    ALL_TRANSLATED_PAGES,
    HAND_AUTHORED_ROUTES,
    LOCALES,
    REFERENCE_DOCS,
    REPO_BLOB_BASE,
    TIER1_GUIDES,
    ReferenceDoc,
    guide_source_rel,
    guide_stage_rel,
    guide_url,
    hand_source_rel,
    source_to_site_url_map,
)

ROOT = Path(__file__).resolve().parent.parent
STAGE = ROOT / ".site-stage"
SRC = ROOT / "src"
PUBLIC_SRC = ROOT / "docs" / "site" / "public"

CODE_SPAN_RE = re.compile(r"(?<!`)(?P<ticks>`+)(?!`)(?:(?!(?P=ticks)).)+?(?<!`)(?P=ticks)(?!`)")
INLINE_TOKEN_RE = re.compile(
    r"(?P<code>(?<!`)(?P<ticks>`+)(?!`)(?:(?!(?P=ticks)).)+?(?<!`)(?P=ticks)(?!`))"
    r"|(?P<label>!?\[(?:(?<!`)(?P<lticks>`+)(?!`)(?:(?!(?P=lticks)).)+?(?<!`)(?P=lticks)(?!`)|[^\]])*\])\((?P<dest>[^)\n]+)\)"
)
FENCE_RE = re.compile(r"^(\s*)(`{3,}|~{3,})")


def split_target(raw: str) -> tuple[str, str]:
    """Split a Markdown link destination into (href, optional title suffix)."""
    text = raw.strip()
    if text.startswith("<") and ">" in text:
        end = text.index(">")
        return text[1:end], text[end + 1 :]
    parts = text.split(None, 1)
    if len(parts) == 2:
        return parts[0], " " + parts[1]
    return text, ""


def rewrite_href(href: str, source_path: Path, url_map: dict[str, str]) -> str:
    if not href or href.startswith(("#", "http://", "https://", "mailto:", "data:")):
        return href
    if href.startswith("/"):
        # Already a site-root asset or URL (e.g. /screens/..., /en/docs/...)
        return href

    # Split off query and fragment
    base = href
    fragment = ""
    if "#" in base:
        base, frag = base.split("#", 1)
        fragment = "#" + frag
    query = ""
    if "?" in base:
        base, q = base.split("?", 1)
        query = "?" + q

    if not base:
        return href

    resolved = (source_path.parent / unquote(base)).resolve()
    try:
        rel = resolved.relative_to(ROOT).as_posix()
    except ValueError:
        raise RuntimeError(
            f"{source_path.relative_to(ROOT)}: relative link target escapes repository root: {href!r}"
        ) from None

    # Public static asset referenced via relative path
    if rel.startswith("docs/site/public/"):
        asset_rel = rel.removeprefix("docs/site/public/")
        return f"/{asset_rel}{query}{fragment}"

    # Published Markdown page in the site manifest
    if rel in url_map:
        return f"{url_map[rel]}{query}{fragment}"

    # Directory or unpublished repo file -> link to RemGraph GitHub repository
    if resolved.exists():
        kind = "tree" if resolved.is_dir() else "blob"
        repo_base = REPO_BLOB_BASE.replace("/blob/main/", f"/{kind}/main/")
        return f"{repo_base}{rel}{query}{fragment}"

    raise RuntimeError(f"{source_path.relative_to(ROOT)}: broken relative link target {href!r}")


def escape_vue_mustache_in_prose(segment: str) -> str:
    """Prevent Vue template interpolation on literal {{ ... }} in canonical docs prose."""
    return segment.replace("{{", "&#123;&#123;").replace("}}", "&#125;&#125;")


def escape_vue_mustache_in_label(label: str) -> str:
    """Escape literal {{ ... }} in link labels while preserving inline code spans."""
    out: list[str] = []
    pos = 0
    for match in CODE_SPAN_RE.finditer(label):
        out.append(escape_vue_mustache_in_prose(label[pos : match.start()]))
        out.append(match.group(0))
        pos = match.end()
    out.append(escape_vue_mustache_in_prose(label[pos:]))
    return "".join(out)


def rewrite_prose_block(block: str, source_path: Path, url_map: dict[str, str], escape_mustache: bool) -> str:
    out: list[str] = []
    pos = 0
    for match in INLINE_TOKEN_RE.finditer(block):
        plain = block[pos : match.start()]
        out.append(escape_vue_mustache_in_prose(plain) if escape_mustache else plain)
        if match.group("code") is not None:
            out.append(match.group("code"))
        else:
            label = match.group("label")
            if escape_mustache:
                label = escape_vue_mustache_in_label(label)
            raw_dest = match.group("dest")
            href, suffix = split_target(raw_dest)
            new_href = rewrite_href(href, source_path, url_map)
            out.append(f"{label}({new_href}{suffix})")
        pos = match.end()
    tail = block[pos:]
    out.append(escape_vue_mustache_in_prose(tail) if escape_mustache else tail)
    return "".join(out)


def transform_markdown(text: str, source_path: Path, url_map: dict[str, str], escape_mustache: bool = False) -> str:
    """Rewrite relative links outside fenced code blocks and inline code spans."""
    out_chunks: list[str] = []
    prose_buf: list[str] = []
    in_fence = False
    fence_char = ""
    fence_len = 0

    def flush_prose() -> None:
        if prose_buf:
            out_chunks.append(rewrite_prose_block("".join(prose_buf), source_path, url_map, escape_mustache))
            prose_buf.clear()

    for line in text.splitlines(keepends=True):
        m = FENCE_RE.match(line)
        if m:
            marker = m.group(2)
            if not in_fence:
                flush_prose()
                in_fence = True
                fence_char = marker[0]
                fence_len = len(marker)
                out_chunks.append(line)
                continue
            elif marker[0] == fence_char and len(marker) >= fence_len and line.strip() == marker:
                in_fence = False
                out_chunks.append(line)
                continue

        if in_fence:
            out_chunks.append(line)
        else:
            prose_buf.append(line)

    flush_prose()
    return "".join(out_chunks)


DARK_TOKENS_RE = re.compile(
    r"/\*\s*@dark-tokens:start\s*\*/(?P<body>.*?)/\*\s*@dark-tokens:end\s*\*/",
    re.DOTALL,
)


def build_nojs_dark_css(custom_css_path: Path) -> str:
    """Generate the no-JS dark fallback stylesheet from the single dark-token block in custom.css."""
    raw = custom_css_path.read_text(encoding="utf-8")
    match = DARK_TOKENS_RE.search(raw)
    if not match:
        raise RuntimeError(
            f"{custom_css_path}: missing /* @dark-tokens:start */ ... /* @dark-tokens:end */ block"
        )
    token_lines = [
        f"    {line.strip()}" if line.strip() else ""
        for line in match.group("body").strip("\n").splitlines()
    ]
    dark_tokens = "\n".join(token_lines)
    return (
        "/* Auto-generated by scripts/prepare-site.py from src/.vitepress/theme/custom.css */\n"
        "@media (prefers-color-scheme: dark) {\n"
        "  :root {\n"
        "    --vp-c-bg: #1b1b1f;\n"
        "    --vp-c-bg-alt: #161618;\n"
        "    --vp-c-bg-elv: #202127;\n"
        "    --vp-c-bg-soft: #202127;\n"
        "    --vp-c-border: #3c3f44;\n"
        "    --vp-c-divider: #2e2e32;\n"
        "    --vp-c-gutter: #000000;\n"
        "    --vp-c-text-1: rgba(255, 255, 245, 0.86);\n"
        "    --vp-c-text-2: rgba(235, 235, 245, 0.6);\n"
        "    --vp-c-text-3: rgba(235, 235, 245, 0.38);\n"
        "    --vp-c-default-soft: rgba(101, 117, 133, 0.16);\n"
        "    --vp-nav-bg-color: var(--vp-c-bg);\n"
        "    --vp-code-bg: var(--vp-c-default-soft);\n"
        "    --vp-code-block-bg: var(--vp-c-bg-alt);\n"
        f"{dark_tokens}\n"
        "  }\n\n"
        '  .vp-doc [class*="language-"] code span {\n'
        "    color: var(--shiki-dark, var(--vp-c-text-1)) !important;\n"
        "  }\n\n"
        '  .rg-screen-figure[data-has-dark="true"] .rg-screen-light {\n'
        "    display: none;\n"
        "  }\n\n"
        '  .rg-screen-figure[data-has-dark="true"] .rg-screen-dark {\n'
        "    display: block;\n"
        "  }\n\n"
        "  .rg-demo-poster-light {\n"
        "    display: none;\n"
        "  }\n\n"
        "  .rg-demo-poster-dark {\n"
        "    display: block;\n"
        "  }\n\n"
        '  .rg-status-tag[data-status="preview"] {\n'
        "    color: #fbbf24;\n"
        "  }\n\n"
        '  .rg-status-tag[data-status="available"] {\n'
        "    color: #34d399;\n"
        "  }\n"
        "}\n"
    )


def write_staged(rel_path: str, content: str) -> None:
    dest = STAGE / rel_path
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(content, encoding="utf-8")


def pointer_page_content(locale: str, title: str, en_url: str) -> str:
    if locale == "zh":
        return (
            "---\n"
            "pointer: true\n"
            f"title: {title}\n"
            "---\n\n"
            f"# {title}\n\n"
            "本参考文档以英文为权威版本，并与 RemGraph 文档站点同域发布。\n\n"
            f"- [阅读英文原版（English）]({en_url})\n"
            "- [返回中文文档目录](/docs/)\n"
        )
    if locale == "vi":
        return (
            "---\n"
            "pointer: true\n"
            f"title: {title}\n"
            "---\n\n"
            f"# {title}\n\n"
            "Tài liệu tham chiếu này được duy trì bằng tiếng Anh làm bản gốc và phát hành trên cùng domain của RemGraph.\n\n"
            f"- [Đọc bản gốc tiếng Anh (English)]({en_url})\n"
            "- [Quay lại mục lục tài liệu tiếng Việt](/vi/docs/)\n"
        )
    raise ValueError(f"Unexpected pointer locale: {locale}")


def stage_reference(ref: ReferenceDoc, url_map: dict[str, str]) -> None:
    src_path = ROOT / ref.source
    if not src_path.is_file():
        raise FileNotFoundError(f"Missing canonical reference source: {ref.source}")
    raw = src_path.read_text(encoding="utf-8")
    transformed = transform_markdown(raw, src_path, url_map, escape_mustache=True)
    write_staged(ref.stage_rel("en"), transformed)
    write_staged(ref.stage_rel("zh"), pointer_page_content("zh", ref.title_zh, ref.en_url))
    write_staged(ref.stage_rel("vi"), pointer_page_content("vi", ref.title_vi, ref.en_url))


def main() -> int:
    if STAGE.exists():
        shutil.rmtree(STAGE)
    STAGE.mkdir(parents=True, exist_ok=True)

    # 1. Copy VitePress config and theme
    vp_src = SRC / ".vitepress"
    if not vp_src.is_dir():
        raise FileNotFoundError("Missing src/.vitepress directory")
    shutil.copytree(
        vp_src,
        STAGE / ".vitepress",
        ignore=shutil.ignore_patterns("dist", "cache"),
    )

    # 2. Copy static public assets from docs/site/public/ and generate no-JS dark fallback CSS
    if not PUBLIC_SRC.is_dir():
        raise FileNotFoundError("Missing docs/site/public directory")
    shutil.copytree(PUBLIC_SRC, STAGE / "public")
    nojs_dark_css = build_nojs_dark_css(vp_src / "theme" / "custom.css")
    (STAGE / "public" / "nojs-dark.css").write_text(nojs_dark_css, encoding="utf-8")

    url_map = source_to_site_url_map()

    # 3. Stage hand-authored homes and docs indexes from src/
    for locale in LOCALES:
        for route_rel in HAND_AUTHORED_ROUTES:
            src_rel = hand_source_rel(locale, route_rel)
            src_path = ROOT / src_rel
            if not src_path.is_file():
                raise FileNotFoundError(f"Missing hand-authored source: {src_rel}")
            raw = src_path.read_text(encoding="utf-8")
            transformed = transform_markdown(raw, src_path, url_map)
            stage_rel = src_rel.removeprefix("src/")
            write_staged(stage_rel, transformed)

    # 4. Stage translated guide and info pages from docs/site/
    for locale in LOCALES:
        for page_rel in ALL_TRANSLATED_PAGES:
            src_rel = guide_source_rel(locale, page_rel)
            src_path = ROOT / src_rel
            stage_rel = guide_stage_rel(locale, page_rel)
            if src_path.is_file():
                raw = src_path.read_text(encoding="utf-8")
                transformed = transform_markdown(raw, src_path, url_map)
                write_staged(stage_rel, transformed)
            elif locale == "vi" and page_rel not in TIER1_GUIDES:
                # Allowed Tier 2 fallback: explicit pointer to EN page on same origin
                en_target = guide_url("en", page_rel)
                title = page_rel.removesuffix(".md").split("/")[-1].replace("-", " ").title()
                write_staged(stage_rel, pointer_page_content("vi", title, en_target))
            else:
                raise FileNotFoundError(f"Missing required translated page: {src_rel}")

    # 5. Stage all 14 canonical EN reference pages + ZH/VI pointer pages
    for ref in REFERENCE_DOCS:
        stage_reference(ref, url_map)

    print(
        f"prepare-site: OK (staged 3 locales, {len(ALL_TRANSLATED_PAGES)} guide/info pages x3, "
        f"{len(REFERENCE_DOCS)} EN references + ZH/VI pointers, and public assets)"
    )
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        print(f"prepare-site: ERROR: {exc}", file=sys.stderr)
        raise SystemExit(1)
