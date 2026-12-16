#!/usr/bin/env python3
"""Single authoritative route and source manifest for the RemGraph website.

Shared by scripts/prepare-site.py (staging/build) and scripts/check-site-dist.py
(post-build verification) so source mapping and dist checks never drift.
"""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

REPO_BLOB_BASE = "https://github.com/HungNguyenThac/rem-graph/blob/main/"

LOCALES: dict[str, dict[str, str]] = {
    "en": {"prefix": "", "lang": "en"},
    "zh": {"prefix": "/zh", "lang": "zh-CN"},
    "vi": {"prefix": "/vi", "lang": "vi"},
}

# Hand-authored pages in src/ (relative to locale prefix)
HAND_AUTHORED_ROUTES: tuple[str, ...] = (
    "index.md",
    "docs/index.md",
)

# Guide / info pages authored per locale under docs/site/ (ZH), docs/site/en/ (EN), docs/site/vi/ (VI)
TIER1_GUIDES: tuple[str, ...] = (
    "guide/what-is-rem-graph.md",
    "guide/install.md",
    "guide/quick-start.md",
    "guide/agents.md",
    "guide/hooks.md",
    "guide/terms.md",
    "guide/flows.md",
    "guide/layer-lens.md",
    "guide/configuration.md",
    "guide/viewer.md",
    "guide/keeping-current.md",
)

TIER2_PAGES: tuple[str, ...] = (
    "reference/faq.md",
    "reference/community.md",
    "privacy.md",
    "developers.md",
)

ALL_TRANSLATED_PAGES: tuple[str, ...] = TIER1_GUIDES + TIER2_PAGES


@dataclass(frozen=True)
class ReferenceDoc:
    source: str  # Repo-relative path under docs/
    section: str  # "reference" or "dev"
    slug: str
    title_en: str
    title_zh: str
    title_vi: str

    @property
    def en_url(self) -> str:
        return f"/docs/{self.section}/{self.slug}"

    def locale_url(self, locale: str) -> str:
        prefix = LOCALES[locale]["prefix"]
        return f"{prefix}/docs/{self.section}/{self.slug}"

    def stage_rel(self, locale: str) -> str:
        prefix = LOCALES[locale]["prefix"].lstrip("/")
        base = f"{prefix}/docs/{self.section}/{self.slug}.md" if prefix else f"docs/{self.section}/{self.slug}.md"
        return base


REFERENCE_DOCS: tuple[ReferenceDoc, ...] = (
    ReferenceDoc("docs/cli.md", "reference", "cli", "CLI Reference", "CLI 参考", "Tham chiếu CLI"),
    ReferenceDoc("docs/mcp.md", "reference", "mcp", "MCP Reference", "MCP 参考", "Tham chiếu MCP"),
    ReferenceDoc("docs/ui.md", "reference", "ui", "Browser Viewer Reference", "浏览器查看器参考", "Tham chiếu trình xem trình duyệt"),
    ReferenceDoc("docs/languages.md", "reference", "languages", "Supported Languages", "支持的语言", "Ngôn ngữ hỗ trợ"),
    ReferenceDoc("docs/godot.md", "reference", "godot", "Godot Support", "Godot 支持", "Hỗ trợ Godot"),
    ReferenceDoc("docs/troubleshooting.md", "reference", "troubleshooting", "Troubleshooting", "故障排查", "Xử lý sự cố"),
    ReferenceDoc("docs/architecture.md", "dev", "architecture", "Architecture", "架构设计", "Kiến trúc"),
    ReferenceDoc("docs/data-model.md", "dev", "data-model", "Data Model", "数据模型", "Mô hình dữ liệu"),
    ReferenceDoc("docs/equivalence.md", "dev", "equivalence", "Equivalence", "等价性说明", "Tương đương hành vi"),
    ReferenceDoc("docs/grammar-manifest.md", "dev", "grammar-manifest", "Grammar Manifest", "语法清单", "Danh mục grammar"),
    ReferenceDoc("docs/embedded-extraction.md", "dev", "embedded-extraction", "Embedded Extraction", "嵌入式提取", "Trích xuất mã nhúng"),
    ReferenceDoc("docs/benchmark.md", "dev", "benchmark", "Benchmark", "基准测试", "Benchmark"),
    ReferenceDoc("docs/benchmark-results.md", "dev", "benchmark-results", "Benchmark Results", "基准测试结果", "Kết quả benchmark"),
    ReferenceDoc("docs/benchmark-comparison.md", "dev", "benchmark-comparison", "Benchmark Comparison", "基准对比", "So sánh benchmark"),
)

# Custom components allowed in site/docs Markdown
ALLOWED_CUSTOM_COMPONENTS: frozenset[str] = frozenset(
    {
        "ScreenFigure",
        "StatusTag",
        "QrCode",
        "Badge",
        "HomePage",
        "MarketingShell",
        "PageHero",
        "FeatureSplit",
        "CtaBanner",
        "FaqAccordion",
        "FlowDiagram",
        "DownloadPage",
        "ProductPage",
        "UseCasePage",
        "UseCasesListPage",
        "ComparePage",
        "BenchmarksPage",
        "BlogHubPage",
        "ContactPage",
    }
)
REQUIRED_HOME_INSTALL_SNIPPETS: tuple[str, ...] = (
    "scripts/install.sh",
    "scripts/install.ps1",
    "cargo install --locked --git",
)
LEGACY_FORBIDDEN_COMPONENTS: tuple[str, ...] = (
    "HomeIndex",
    "HomeSteps",
    "SplitBlock",
    "HomePlatforms",
    "HomePrivacy",
    "HomeScope",
    "HomeHero",
    "ArchitectureShowcase",
    "BlueprintScene",
    "HeroIsometricDemo",
    "LayerLensCompare",
    "MemgraphHome",
)

# Legacy / banned strings that must NEVER appear in emitted HTML
FORBIDDEN_DIST_SUBSTRINGS: tuple[str, ...] = (
    "firlab.app",
    "sunerpy/firlab",
    'href="/rem-graph/',
    'src="/rem-graph/',
    "/sites/memgraph/",
    "sub-millisecond",
    "sub millisecond",
    "sub-ms",
    "亚毫秒",
)

# Banned strings allowed only on explicit canonical routes (e.g. benchmark comparisons / upstream equivalence log)
FORBIDDEN_DIST_SUBSTRINGS_ALLOWLIST: dict[str, frozenset[str]] = {
    "codegraph-rust": frozenset(
        {
            "/docs/dev/benchmark-comparison",
            "/docs/dev/equivalence",
        }
    ),
}


def guide_source_rel(locale: str, page_rel: str) -> str:
    if locale == "zh":
        return f"docs/site/{page_rel}"
    return f"docs/site/{locale}/{page_rel}"


def guide_url(locale: str, page_rel: str) -> str:
    slug = page_rel.removesuffix(".md")
    prefix = LOCALES[locale]["prefix"]
    return f"{prefix}/docs/{slug}"


def guide_stage_rel(locale: str, page_rel: str) -> str:
    prefix = LOCALES[locale]["prefix"].lstrip("/")
    return f"{prefix}/docs/{page_rel}" if prefix else f"docs/{page_rel}"


def hand_source_rel(locale: str, route_rel: str) -> str:
    prefix = LOCALES[locale]["prefix"].lstrip("/")
    return f"src/{prefix}/{route_rel}" if prefix else f"src/{route_rel}"


def hand_url(locale: str, route_rel: str) -> str:
    prefix = LOCALES[locale]["prefix"]
    if route_rel == "index.md":
        return f"{prefix}/" if prefix else "/"
    if route_rel == "docs/index.md":
        return f"{prefix}/docs/"
    raise ValueError(f"Unsupported hand-authored route: {route_rel}")


def marketing_source_rel(locale: str, slug: str) -> str:
    prefix = LOCALES[locale]["prefix"].lstrip("/")
    return f"src/{prefix}/{slug}.md" if prefix else f"src/{slug}.md"


def marketing_url(locale: str, slug: str) -> str:
    prefix = LOCALES[locale]["prefix"]
    return f"{prefix}/{slug}" if prefix else f"/{slug}"


RESERVED_MARKETING_SLUGS: frozenset[str] = frozenset(
    {"index", "docs"} | {info["prefix"].lstrip("/") for info in LOCALES.values() if info["prefix"]}
)


def discover_marketing_pages(repo_root: Path | None = None) -> list[tuple[str, str]]:
    """Discover hand-authored marketing subpages under src/<slug>.md, src/<dir>/<slug>.md, and locale mirrors."""
    root = repo_root if repo_root is not None else Path(__file__).resolve().parent.parent
    found: list[tuple[str, str]] = []
    for locale in LOCALES:
        prefix = LOCALES[locale]["prefix"].lstrip("/")
        base_dir = root / "src" / prefix if prefix else root / "src"
        if not base_dir.is_dir():
            continue
        for md_file in sorted(base_dir.rglob("*.md")):
            rel = md_file.relative_to(base_dir)
            parts = rel.parts
            if any(part.startswith(("_", ".")) for part in parts):
                continue
            if md_file.name == "index.md":
                continue
            if len(parts) == 1:
                slug = md_file.stem
                if slug in RESERVED_MARKETING_SLUGS:
                    raise ValueError(
                        f"marketing subpage {md_file.relative_to(root).as_posix()!r} uses reserved slug {slug!r}"
                    )
            else:
                if parts[0] in RESERVED_MARKETING_SLUGS:
                    continue
                slug = rel.with_suffix("").as_posix()
            found.append((locale, slug))
    return found


def source_to_site_url_map(repo_root: Path | None = None) -> dict[str, str]:
    """Map every published repo-relative source file path to its canonical site URL."""
    mapping: dict[str, str] = {}
    for locale in LOCALES:
        for route_rel in HAND_AUTHORED_ROUTES:
            mapping[hand_source_rel(locale, route_rel)] = hand_url(locale, route_rel)
        for page_rel in ALL_TRANSLATED_PAGES:
            mapping[guide_source_rel(locale, page_rel)] = guide_url(locale, page_rel)
    for locale, slug in discover_marketing_pages(repo_root):
        mapping[marketing_source_rel(locale, slug)] = marketing_url(locale, slug)
    for ref in REFERENCE_DOCS:
        mapping[ref.source] = ref.en_url
    # Legacy docs/site home pages map to the new locale homes if ever linked
    mapping["docs/site/index.md"] = "/zh/"
    mapping["docs/site/en/index.md"] = "/"
    mapping["docs/site/vi/index.md"] = "/vi/"
    return mapping
