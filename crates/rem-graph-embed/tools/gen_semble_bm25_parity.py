"""Regenerate tests/fixtures/semble_bm25_parity.json from the real Semble.

Run from the repository root with Semble's interpreter:

    ~/.local/share/uv/tools/semble/bin/python -I crates/rem-graph-embed/tools/gen_semble_bm25_parity.py
"""

import json
from pathlib import Path

import semble
from semble.index.bm25 import BM25
from semble.index.sparse import enrich_for_bm25
from semble.tokens import tokenize
from semble.types import Chunk

OUT = Path("crates/rem-graph-embed/tests/fixtures/semble_bm25_parity.json")

TEXTS = [
    "",
    "HandlerStack getHTTPResponse XMLParser my_func __init__ _private __x__",
    "ABC ABCd ABCDef aB AbC a1b2 HTTP2Server x86_64 IPv6Addr utf8ToUTF16 iOSApp",
    "snake__double _leading trailing_ CONSTANT_CASE Mixed_Case_with_camelCase",
    "Café naïve-résumé 中文foo éfoo foo123bar 9lives _9 __ ___a",
    "fn parse_config(path: &Path) -> Result<Config> { self.getValue(); }",
]

PATHS = [
    "src/main.rs",
    "a/b/c/d/e.d.ts",
    ".gitignore",
    "Makefile",
    "x.",
    "./rel/path/file.tar.gz",
    "deep/one/two/three/four/__init__.py",
    "noext/README",
]

SOURCES = [
    "crates/rem-graph-mcp/src/engine.rs",
    "crates/rem-graph-store/src/schema.rs",
    "crates/rem-graph-embed/src/bm25.rs",
    "scripts/docs-check.py",
    "ui/src/main.ts",
    "docs/README.md",
]

QUERIES = [
    "skip unchanged files",
    "parse config",
    "BM25 score tokenize",
    "SchemaVersion migration",
    "explore",
    "the the the",
    "zzznotaterm",
    "",
]


def main() -> None:
    chunks = []
    for src in SOURCES:
        text = Path(src).read_text(encoding="utf-8")
        for i in range(4):
            chunks.append({"path": src, "content": text[i * 750 : (i + 1) * 750]})
    index = BM25()
    for i, c in enumerate(chunks):
        enriched = enrich_for_bm25(Chunk(content=c["content"], file_path=c["path"], start_line=1, end_line=1))
        index.add_document(str(i), tokenize(enriched))
    index.set_doc_order([str(i) for i in range(len(chunks))])
    fixture = {
        "meta": {"semble": semble.__version__ if hasattr(semble, "__version__") else "?"},
        "tokens": [{"text": t, "tokens": tokenize(t)} for t in TEXTS + [c["content"] for c in chunks[:6]]],
        "enrich": [
            {"path": p, "out": enrich_for_bm25(Chunk(content="body", file_path=p, start_line=1, end_line=1))}
            for p in PATHS
        ],
        "chunks": chunks,
        "queries": [{"query": q, "scores": [float(s) for s in index.get_scores(tokenize(q))]} for q in QUERIES],
    }
    OUT.write_text(json.dumps(fixture, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
