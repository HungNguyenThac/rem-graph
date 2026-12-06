"""Regenerate tests/fixtures/semble_chunk_parity.json from the real Semble.

Run from the repository root with Semble's interpreter:

    ~/.local/share/uv/tools/semble/bin/python -I crates/rem-graph-embed/tools/gen_semble_chunk_parity.py

Grammar versions in semble_grammars (sources.json) equal rem-graph-extract's for
python, rust, go and javascript, so tree chunks must match byte for byte.
"""

import json
from pathlib import Path

from semble.chunking.chunking import chunk_source

OUT = Path("crates/rem-graph-embed/tests/fixtures/semble_chunk_parity.json")

GO = """package main

import (
\t"fmt"
\t"strings"
)

// Server holds routes.
type Server struct {
\troutes map[string]func(string) string
\tname   string
}

func NewServer(name string) *Server {
\treturn &Server{routes: map[string]func(string) string{}, name: name}
}

func (s *Server) Handle(path string, fn func(string) string) { s.routes[path] = fn }

func (s *Server) Dispatch(path, body string) string {
""" + "".join(
    f'\tif strings.HasPrefix(path, "/route{i}") {{\n\t\treturn fmt.Sprintf("route {i}: %s", body)\n\t}}\n'
    for i in range(40)
) + """\treturn "not found"
}

func main() { fmt.Println(NewServer("x").Dispatch("/route3", "hi")) }
"""

CASES = [
    ("python", "scripts/docs-check.py"),
    ("python", "examples/llm_orchestration.py"),
    ("rust", "crates/rem-graph-store/src/schema.rs"),
    ("rust", "crates/rem-graph-embed/src/chunk.rs"),
    ("javascript", "docs/site/tools/capture-screens.mjs"),
    ("javascript", "crates/rem-graph-ui/viewer/assets/index-BvM1XijM.js"),
    (None, "README.md"),
    (None, "docs/README.md"),
]


def main() -> None:
    sources = [(lang, path, Path(path).read_text(encoding="utf-8")) for lang, path in CASES]
    sources[5] = (sources[5][0], sources[5][1], sources[5][2][:6000])  # minified bundle, cut mid-token
    sources.append(("go", "inline.go", GO))
    sources.append((None, "crlf.txt", "a\r\nb\rc\x0bd\x0ce\x1cf\x85g\u2028h\u2029" + "é" * 800 + "\nend"))
    sources.append((None, "blank.txt", " \n\t "))
    sources.append(("python", "tiny.py", "\n\n# c\nx = 1\ny = 2\n\n"))  # root < MIN_CHUNK_SIZE
    sources.append((None, "crlf-edge.txt", ("x" * 749 + "\r\n") * 2 + "end"))  # 750 lands between \r and \n
    cases = []
    for lang, path, src in sources:
        chunks = chunk_source(src, path, lang)
        cases.append(
            {
                "language": lang,
                "path": path,
                "source": src,
                "chunks": [[c.content, c.start_line, c.end_line] for c in chunks],
            }
        )
    OUT.write_text(json.dumps({"cases": cases}, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"wrote {len(cases)} cases, {sum(len(c['chunks']) for c in cases)} chunks to {OUT}")


if __name__ == "__main__":
    main()
