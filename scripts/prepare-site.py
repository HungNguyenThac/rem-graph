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

from html import escape as html_escape
import json
import os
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
    discover_marketing_pages,
    guide_source_rel,
    guide_stage_rel,
    guide_url,
    hand_source_rel,
    hand_url,
    marketing_source_rel,
    marketing_url,
    source_to_site_url_map,
)
from site_seo import OG_LOCALES, build_route_seo_manifest

DEFAULT_LOCALE_DESCRIPTIONS: dict[str, str] = {
    "zh": "为 AI agent 节省 61% API Token（内容降 80.9%），100% 本机零数据外泄：Layer-Lens 隔离多分支工作树、Terms 映射团队术语、Flows 校验业务链路，原生 MCP 接入 15+ 编码助手。",
    "en": "Cut AI agent API tokens by 61% (−80.9% content), 100% local with zero data leaks: branch-isolated Layer-Lens worktrees, team Terms, verified Business Flows & MCP for 15+ agents.",
    "vi": "Giảm 61% API token cho AI agent (−80.9% nội dung), chạy 100% cục bộ không rò rỉ dữ liệu: Layer-Lens tách nhánh worktree, Terms ánh xạ ngôn ngữ đội ngũ, Flows kiểm chứng luồng nghiệp vụ & MCP cho 15+ agent.",
}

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


MERMAID_NODE_RE = re.compile(r"^([A-Za-z0-9_]+)\s*(?:\[\(([^)]+)\)\]|\[([^\]]+)\])?$")


def render_mermaid_graph_svg(body: str) -> str | None:
    """Render simple Mermaid `graph TD`/`graph LR` flowcharts to theme-aware SVG at build time."""
    # ponytail: lightweight layered DAG/cycle renderer for architecture.md; swap for mermaid-cli if sequence/ER diagrams are added.
    lines = [ln.strip() for ln in body.splitlines() if ln.strip() and not ln.strip().startswith("%%")]
    if not lines:
        return None
    header = lines[0].split()
    if len(header) < 2 or header[0] not in {"graph", "flowchart"} or header[1] not in {"TD", "TB", "LR"}:
        return None
    direction = "LR" if header[1] == "LR" else "TD"

    nodes: dict[str, tuple[str, bool]] = {}  # id -> (label, is_db)
    order: list[str] = []
    edges: list[tuple[str, str]] = []

    def register_node(token: str) -> str | None:
        m = MERMAID_NODE_RE.match(token.strip())
        if not m:
            return None
        nid, db_lbl, rect_lbl = m.group(1), m.group(2), m.group(3)
        if nid not in nodes:
            nodes[nid] = (db_lbl or rect_lbl or nid, bool(db_lbl))
            order.append(nid)
        elif db_lbl or rect_lbl:
            nodes[nid] = (db_lbl or rect_lbl, bool(db_lbl))
        return nid

    for ln in lines[1:]:
        if "-->" in ln:
            parts = [p.strip() for p in ln.split("-->")]
            ids = [register_node(p) for p in parts]
            if any(i is None for i in ids):
                return None
            for u, v in zip(ids, ids[1:]):
                assert u is not None and v is not None
                edges.append((u, v))
        else:
            if register_node(ln) is None:
                return None

    if not nodes:
        return None

    # Compute topological rank via bounded relaxation (cycle-safe)
    rank: dict[str, int] = {n: 0 for n in order}
    for _ in range(len(order)):
        changed = False
        for u, v in edges:
            if rank[u] + 1 > rank[v] and rank[u] + 1 < len(order):
                rank[v] = rank[u] + 1
                changed = True
        if not changed:
            break

    layers: dict[int, list[str]] = {}
    for n in order:
        layers.setdefault(rank[n], []).append(n)
    sorted_ranks = sorted(layers)

    node_w = {n: max(124, min(250, len(nodes[n][0]) * 7 + 28)) for n in order}
    node_h = 38
    gap_main = 56 if direction == "TD" else 52
    gap_cross = 18 if direction == "TD" else 16
    pad = 24

    pos: dict[str, tuple[float, float]] = {}
    if direction == "TD":
        layer_widths = {
            r: sum(node_w[n] for n in layers[r]) + gap_cross * max(0, len(layers[r]) - 1)
            for r in sorted_ranks
        }
        max_w = max(layer_widths.values())
        total_w = max_w + pad * 2
        total_h = len(sorted_ranks) * node_h + max(0, len(sorted_ranks) - 1) * gap_main + pad * 2
        for idx, r in enumerate(sorted_ranks):
            y = pad + idx * (node_h + gap_main)
            x = pad + (max_w - layer_widths[r]) / 2
            for n in layers[r]:
                pos[n] = (x, y)
                x += node_w[n] + gap_cross
    else:
        col_widths = {r: max(node_w[n] for n in layers[r]) for r in sorted_ranks}
        col_heights = {
            r: len(layers[r]) * node_h + gap_cross * max(0, len(layers[r]) - 1) for r in sorted_ranks
        }
        max_h = max(col_heights.values())
        total_w = sum(col_widths.values()) + max(0, len(sorted_ranks) - 1) * gap_main + pad * 2
        total_h = max_h + pad * 2
        x = float(pad)
        for r in sorted_ranks:
            y = pad + (max_h - col_heights[r]) / 2
            for n in layers[r]:
                dx = (col_widths[r] - node_w[n]) / 2
                pos[n] = (x + dx, y)
                y += node_h + gap_cross
            x += col_widths[r] + gap_main

    marker_id = f"rg-mm-arrow-{abs(hash(body)) % 100000}"
    svg_edges: list[str] = []
    for u, v in edges:
        ux, uy = pos[u]
        vx, vy = pos[v]
        uw, vw = node_w[u], node_w[v]
        if direction == "TD":
            x1, y1 = ux + uw / 2, uy + node_h
            x2, y2 = vx + vw / 2, vy
            if y2 > y1:
                my = (y1 + y2) / 2
                d = f"M{x1:.1f},{y1:.1f} C{x1:.1f},{my:.1f} {x2:.1f},{my:.1f} {x2:.1f},{y2:.1f}"
            else:
                d = f"M{x1:.1f},{uy:.1f} C{x1:.1f},{uy - 24:.1f} {x2:.1f},{vy + node_h + 24:.1f} {x2:.1f},{vy + node_h:.1f}"
        else:
            x1, y1 = ux + uw, uy + node_h / 2
            x2, y2 = vx, vy + node_h / 2
            if x2 > x1:
                mx = (x1 + x2) / 2
                d = f"M{x1:.1f},{y1:.1f} C{mx:.1f},{y1:.1f} {mx:.1f},{y2:.1f} {x2:.1f},{y2:.1f}"
            else:
                # Cycle back-edge routed cleanly below the two nodes
                by = max(uy, vy) + node_h + 24
                d = f"M{ux + uw / 2:.1f},{uy + node_h:.1f} C{ux + uw / 2:.1f},{by:.1f} {vx + vw / 2:.1f},{by:.1f} {vx + vw / 2:.1f},{vy + node_h:.1f}"
                total_h = max(total_h, by + 16)
        svg_edges.append(f'<path class="rg-mm-edge" d="{d}" marker-end="url(#{marker_id})" />')

    svg_nodes: list[str] = []
    for n in order:
        x, y = pos[n]
        w = node_w[n]
        label, is_db = nodes[n]
        cls = "rg-mm-node rg-mm-node-db" if is_db else "rg-mm-node"
        rx = 18 if is_db else 8
        svg_nodes.append(
            f'<g class="{cls}">'
            f'<rect x="{x:.1f}" y="{y:.1f}" width="{w}" height="{node_h}" rx="{rx}" />'
            f'<text x="{x + w / 2:.1f}" y="{y + node_h / 2 + 4:.1f}" text-anchor="middle">{html_escape(label)}</text>'
            "</g>"
        )

    title = "Workspace dependency diagram" if direction == "TD" else "Indexing and query data-flow diagram"
    return (
        f'<div class="rg-mermaid-diagram" role="img" aria-label="{title}">'
        f'<svg viewBox="0 0 {total_w:.0f} {total_h:.0f}" width="{total_w:.0f}" height="{total_h:.0f}" xmlns="http://www.w3.org/2000/svg">'
        f'<defs><marker id="{marker_id}" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">'
        '<path d="M 0 1 L 10 5 L 0 9 z" class="rg-mm-arrow" /></marker></defs>'
        + "".join(svg_edges)
        + "".join(svg_nodes)
        + "</svg></div>\n"
    )


def transform_markdown(text: str, source_path: Path, url_map: dict[str, str], escape_mustache: bool = False) -> str:
    """Rewrite relative links outside fenced code blocks and inline code spans."""
    out_chunks: list[str] = []
    prose_buf: list[str] = []
    in_fence = False
    fence_char = ""
    fence_len = 0
    mermaid_buf: list[str] | None = None
    mermaid_open_line = ""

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
                info = line[m.end() :].strip().lower()
                if info == "mermaid":
                    mermaid_buf = []
                    mermaid_open_line = line
                else:
                    out_chunks.append(line)
                continue
            elif marker[0] == fence_char and len(marker) >= fence_len and line.strip() == marker:
                in_fence = False
                if mermaid_buf is not None:
                    svg = render_mermaid_graph_svg("".join(mermaid_buf))
                    if svg is not None:
                        out_chunks.append(svg)
                    else:
                        out_chunks.append(mermaid_open_line)
                        out_chunks.extend(mermaid_buf)
                        out_chunks.append(line)
                    mermaid_buf = None
                    mermaid_open_line = ""
                else:
                    out_chunks.append(line)
                continue

        if in_fence:
            if mermaid_buf is not None:
                mermaid_buf.append(line)
            else:
                out_chunks.append(line)
        else:
            prose_buf.append(line)

    if mermaid_buf is not None:
        out_chunks.append(mermaid_open_line)
        out_chunks.extend(mermaid_buf)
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
        "  .rgh-uc-icon {\n"
        "    filter: brightness(0) invert(0.92);\n"
        "  }\n\n"
        '  .rg-status-tag[data-status="preview"] {\n'
        "    color: #fbbf24;\n"
        "  }\n\n"
        '  .rg-status-tag[data-status="available"] {\n'
        "    color: #34d399;\n"
        "  }\n"
        "}\n"
    )


def build_cloudflare_worker(worker_src_path: Path, site_target: str) -> str:
    """Render the Cloudflare Pages Advanced Mode _worker.js for preview or production."""
    if site_target not in {"preview", "production"}:
        raise ValueError(f"unsupported site_target {site_target!r}")
    if not worker_src_path.is_file():
        raise FileNotFoundError(f"Missing Cloudflare Pages worker source: {worker_src_path}")
    raw = worker_src_path.read_text(encoding="utf-8")
    if "__SITE_TARGET__" not in raw:
        raise RuntimeError(f"{worker_src_path}: missing __SITE_TARGET__ placeholder")
    return raw.replace("__SITE_TARGET__", site_target)


def build_cloudflare_headers(site_target: str) -> str:
    """Generate Cloudflare Pages _headers matching preview (noindex) or production caching."""
    if site_target not in {"preview", "production"}:
        raise ValueError(f"unsupported site_target {site_target!r}")
    lines = [
        "# Auto-generated by scripts/prepare-site.py for Cloudflare Pages",
        "/*",
        "  X-Content-Type-Options: nosniff",
        "  Referrer-Policy: strict-origin-when-cross-origin",
    ]
    if site_target == "preview":
        lines.append("  X-Robots-Tag: noindex, nofollow")
    lines.extend(
        [
            "",
            "/assets/*",
            "  Cache-Control: public, max-age=31536000, immutable",
            "",
        ]
    )
    return "\n".join(lines)


FRONTMATTER_RE = re.compile(r"\A---\r?\n(.*?)\r?\n---(?:\r?\n|\Z)", re.DOTALL)
MD_IMAGE_RE = re.compile(r"!\[[^\]]*\]\([^)]+\)")
MD_LINK_RE = re.compile(r"\[([^\]]+)\]\([^)]+\)")
HTML_TAG_RE = re.compile(r"<[^>]+>")
HEADING_RE = re.compile(r"^\s*#{1,6}\s+")
LIST_OR_TABLE_RE = re.compile(r"^\s*(?:[-*+]\s+|\d+\.\s+|\|)")


def clean_inline_markdown(text: str) -> str:
    cleaned = MD_IMAGE_RE.sub("", text)
    cleaned = MD_LINK_RE.sub(r"\1", cleaned)
    cleaned = HTML_TAG_RE.sub("", cleaned)
    cleaned = cleaned.replace("&#123;", "{").replace("&#125;", "}")
    cleaned = re.sub(r"`([^`]+)`", r"\1", cleaned)
    cleaned = re.sub(r"(\*\*|__)(.*?)\1", r"\2", cleaned)
    cleaned = re.sub(r"(?<!\w)(\*|_)(.*?)\1(?!\w)", r"\2", cleaned)
    cleaned = re.sub(r"\s+", " ", cleaned).strip()
    return cleaned


def truncate_description(text: str, max_len: int = 160) -> str:
    if len(text) <= max_len:
        return text
    cut = text[: max_len - 1].rstrip()
    for sep in ("。", "；", ". ", "; ", " "):
        idx = cut.rfind(sep)
        if idx >= max_len // 2:
            return cut[: idx + (1 if sep in {"。", "；"} else 0)].rstrip(" ,;:-") + "…"
    return cut + "…"


def extract_lead_description(markdown_text: str, max_len: int = 160) -> str:
    """Extract a clean plain-text description from the first prose paragraph."""
    body = FRONTMATTER_RE.sub("", markdown_text, count=1)
    in_fence = False
    fence_char = ""
    fence_len = 0
    in_html_block = False
    paragraph: list[str] = []
    blockquote_fallback: list[str] = []

    def finish_paragraph(buf: list[str]) -> str:
        return clean_inline_markdown(" ".join(buf))

    for raw_line in body.splitlines():
        line = raw_line.strip()
        fence = FENCE_RE.match(raw_line)
        if fence:
            marker = fence.group(2)
            if not in_fence:
                if paragraph:
                    candidate = finish_paragraph(paragraph)
                    if candidate:
                        return truncate_description(candidate, max_len)
                    paragraph.clear()
                in_fence = True
                fence_char = marker[0]
                fence_len = len(marker)
            elif marker[0] == fence_char and len(marker) >= fence_len and line == marker:
                in_fence = False
            continue
        if in_fence:
            continue

        if re.match(r"^<(?:script|style)\b", line, re.IGNORECASE):
            if not re.search(r"</(?:script|style)>", line, re.IGNORECASE):
                in_html_block = True
            continue
        if in_html_block:
            if re.search(r"</(?:script|style)>", line, re.IGNORECASE):
                in_html_block = False
            continue

        if not line:
            if paragraph:
                candidate = finish_paragraph(paragraph)
                if candidate:
                    return truncate_description(candidate, max_len)
                paragraph.clear()
            continue

        if line.startswith(">"):
            if not paragraph and not blockquote_fallback:
                quote_line = line.lstrip(">").strip()
                if quote_line:
                    blockquote_fallback.append(quote_line)
            continue

        if (
            HEADING_RE.match(line)
            or LIST_OR_TABLE_RE.match(line)
            or line.startswith(":::")
            or line.startswith("<")
            or set(line) <= {"-", "=", "*"}
        ):
            if paragraph:
                candidate = finish_paragraph(paragraph)
                if candidate:
                    return truncate_description(candidate, max_len)
                paragraph.clear()
            continue

        paragraph.append(line)

    if paragraph:
        candidate = finish_paragraph(paragraph)
        if candidate:
            return truncate_description(candidate, max_len)
    if blockquote_fallback:
        candidate = finish_paragraph(blockquote_fallback)
        if candidate:
            return truncate_description(candidate, max_len)
    return ""


TOP_LEVEL_DESC_RE = re.compile(r"^description\s*:(.*)$")


def ensure_frontmatter_description(markdown_text: str, fallback_description: str) -> str:
    """Guarantee every staged Markdown page has a non-empty top-level frontmatter description."""
    match = FRONTMATTER_RE.match(markdown_text)
    if match:
        fm_body = match.group(1)
        fm_lines = fm_body.splitlines()
        empty_desc_idx: int | None = None
        for idx, line in enumerate(fm_lines):
            desc_match = TOP_LEVEL_DESC_RE.match(line)
            if not desc_match:
                continue
            val = desc_match.group(1).strip()
            has_indented_continuation = (
                not val
                and idx + 1 < len(fm_lines)
                and fm_lines[idx + 1].startswith((" ", "\t"))
                and bool(fm_lines[idx + 1].strip())
            )
            if (val and val not in {'""', "''"}) or has_indented_continuation:
                return markdown_text
            empty_desc_idx = idx
            break
        desc = extract_lead_description(markdown_text) or fallback_description
        escaped = json.dumps(desc, ensure_ascii=False)
        if empty_desc_idx is not None:
            fm_lines[empty_desc_idx] = f"description: {escaped}"
        else:
            fm_lines.append(f"description: {escaped}")
        new_fm = "\n".join(fm_lines)
        rest = markdown_text[match.end() :]
        return f"---\n{new_fm}\n---\n{rest}"

    desc = extract_lead_description(markdown_text) or fallback_description
    escaped = json.dumps(desc, ensure_ascii=False)
    return f"---\ndescription: {escaped}\n---\n\n{markdown_text}"


def write_staged(rel_path: str, content: str) -> None:
    dest = STAGE / rel_path
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(content, encoding="utf-8")


def pointer_page_content(locale: str, title: str, en_url: str) -> str:
    if locale == "zh":
        desc = json.dumps(f"{title}（英文权威参考文档导引），与 RemGraph 文档站点同域发布。", ensure_ascii=False)
        return (
            "---\n"
            "pointer: true\n"
            f"title: {title}\n"
            f"description: {desc}\n"
            "---\n\n"
            f"# {title}\n\n"
            "::: info 英文权威文档\n"
            "本参考文档以英文为权威版本，并与 RemGraph 文档站点同域发布。\n"
            ":::\n\n"
            f"- [阅读英文原版（English）]({en_url})\n"
            "- [返回中文文档目录](/zh/docs/)\n"
        )
    if locale == "vi":
        desc = json.dumps(
            f"{title} — trang chỉ dẫn tới tài liệu tham chiếu gốc bằng tiếng Anh trên cùng domain RemGraph.",
            ensure_ascii=False,
        )
        return (
            "---\n"
            "pointer: true\n"
            f"title: {title}\n"
            f"description: {desc}\n"
            "---\n\n"
            f"# {title}\n\n"
            "::: info Tài liệu gốc bằng tiếng Anh\n"
            "Tài liệu tham chiếu này được duy trì bằng tiếng Anh làm bản gốc và phát hành trên cùng domain của RemGraph.\n"
            ":::\n\n"
            f"- [Đọc bản gốc tiếng Anh (English)]({en_url})\n"
            "- [Quay lại mục lục tài liệu tiếng Việt](/vi/docs/)\n"
        )
    raise ValueError(f"Unexpected pointer locale: {locale}")


def stage_reference(
    ref: ReferenceDoc,
    url_map: dict[str, str],
    staged_pages: list[dict[str, object]],
) -> None:
    src_path = ROOT / ref.source
    if not src_path.is_file():
        raise FileNotFoundError(f"Missing canonical reference source: {ref.source}")
    raw = src_path.read_text(encoding="utf-8")
    transformed = transform_markdown(raw, src_path, url_map, escape_mustache=True)
    transformed = ensure_frontmatter_description(transformed, DEFAULT_LOCALE_DESCRIPTIONS["en"])
    write_staged(ref.stage_rel("en"), transformed)
    write_staged(ref.stage_rel("zh"), pointer_page_content("zh", ref.title_zh, ref.en_url))
    write_staged(ref.stage_rel("vi"), pointer_page_content("vi", ref.title_vi, ref.en_url))
    group = f"/docs/{ref.section}/{ref.slug}"
    staged_pages.append({"url": ref.locale_url("en"), "locale": "en", "group": group, "pointer": False})
    staged_pages.append({"url": ref.locale_url("zh"), "locale": "zh", "group": group, "pointer": True})
    staged_pages.append({"url": ref.locale_url("vi"), "locale": "vi", "group": group, "pointer": True})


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

    # 2b. Emit Cloudflare Pages Advanced Mode _worker.js (HTTP 503 switch + headers) and _headers
    site_target = "production" if os.environ.get("SITE_TARGET") == "production" else "preview"
    worker_src = SRC / "cloudflare" / "worker.mjs"
    (STAGE / "public" / "_worker.js").write_text(
        build_cloudflare_worker(worker_src, site_target),
        encoding="utf-8",
    )
    (STAGE / "public" / "_headers").write_text(
        build_cloudflare_headers(site_target),
        encoding="utf-8",
    )

    url_map = source_to_site_url_map(ROOT)
    staged_pages: list[dict[str, object]] = []

    # 3. Stage hand-authored homes and docs indexes from src/
    for locale in LOCALES:
        for route_rel in HAND_AUTHORED_ROUTES:
            src_rel = hand_source_rel(locale, route_rel)
            src_path = ROOT / src_rel
            if not src_path.is_file():
                raise FileNotFoundError(f"Missing hand-authored source: {src_rel}")
            raw = src_path.read_text(encoding="utf-8")
            transformed = transform_markdown(raw, src_path, url_map)
            transformed = ensure_frontmatter_description(transformed, DEFAULT_LOCALE_DESCRIPTIONS[locale])
            stage_rel = src_rel.removeprefix("src/")
            write_staged(stage_rel, transformed)
            group = "/" if route_rel == "index.md" else "/docs/"
            staged_pages.append(
                {
                    "url": hand_url(locale, route_rel),
                    "locale": locale,
                    "group": group,
                    "pointer": False,
                }
            )

    # 3b. Stage auto-discovered marketing subpages from src/<slug>.md and src/<locale>/<slug>.md
    marketing_pages = discover_marketing_pages(ROOT)
    for locale, slug in marketing_pages:
        src_rel = marketing_source_rel(locale, slug)
        src_path = ROOT / src_rel
        raw = src_path.read_text(encoding="utf-8")
        transformed = transform_markdown(raw, src_path, url_map)
        transformed = ensure_frontmatter_description(transformed, DEFAULT_LOCALE_DESCRIPTIONS[locale])
        stage_rel = src_rel.removeprefix("src/")
        write_staged(stage_rel, transformed)
        staged_pages.append(
            {
                "url": marketing_url(locale, slug),
                "locale": locale,
                "group": f"/{slug}",
                "pointer": False,
            }
        )

    # 4. Stage translated guide and info pages from docs/site/
    for locale in LOCALES:
        for page_rel in ALL_TRANSLATED_PAGES:
            src_rel = guide_source_rel(locale, page_rel)
            src_path = ROOT / src_rel
            stage_rel = guide_stage_rel(locale, page_rel)
            group = f"/docs/{page_rel.removesuffix('.md')}"
            if src_path.is_file():
                raw = src_path.read_text(encoding="utf-8")
                transformed = transform_markdown(raw, src_path, url_map)
                transformed = ensure_frontmatter_description(transformed, DEFAULT_LOCALE_DESCRIPTIONS[locale])
                write_staged(stage_rel, transformed)
                staged_pages.append(
                    {
                        "url": guide_url(locale, page_rel),
                        "locale": locale,
                        "group": group,
                        "pointer": False,
                    }
                )
            elif locale == "vi" and page_rel not in TIER1_GUIDES:
                # Allowed Tier 2 fallback: explicit pointer to EN page on same origin
                en_target = guide_url("en", page_rel)
                title = page_rel.removesuffix(".md").split("/")[-1].replace("-", " ").title()
                write_staged(stage_rel, pointer_page_content("vi", title, en_target))
                staged_pages.append(
                    {
                        "url": guide_url(locale, page_rel),
                        "locale": locale,
                        "group": group,
                        "pointer": True,
                    }
                )
            else:
                raise FileNotFoundError(f"Missing required translated page: {src_rel}")

    # 5. Stage all 14 canonical EN reference pages + ZH/VI pointer pages
    for ref in REFERENCE_DOCS:
        stage_reference(ref, url_map, staged_pages)

    # 6. Emit authoritative route SEO manifest for VitePress config (canonical, hreflang, sitemap)
    route_seo_manifest = build_route_seo_manifest(staged_pages)
    write_staged(
        ".vitepress/site-routes.json",
        json.dumps(route_seo_manifest, ensure_ascii=False, indent=2) + "\n",
    )

    print(
        f"prepare-site: OK (staged 3 locales, {len(marketing_pages)} marketing subpages, "
        f"{len(ALL_TRANSLATED_PAGES)} guide/info pages x3, "
        f"{len(REFERENCE_DOCS)} EN references + ZH/VI pointers, route SEO manifest, and public assets)"
    )
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as exc:
        print(f"prepare-site: ERROR: {exc}", file=sys.stderr)
        raise SystemExit(1)
