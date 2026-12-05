"""Regenerate tests/fixtures/model2vec_parity.json from the real Python model2vec.

Run from the repository root with an interpreter that has model2vec (Semble's
tool environment has it) and the model in the Hugging Face cache:

    HF_HUB_OFFLINE=1 ~/.local/share/uv/tools/semble/bin/python -I \
        crates/rem-graph-embed/tools/gen_model2vec_parity.py

Each case is encoded alone (`encode([text])`): model2vec pads a multi-text
batch with [PAD] rows that enter the mean, so batched vectors depend on their
batch-mates. The Rust encoder never pads.
"""

import json
from pathlib import Path

import model2vec
import numpy as np
import tokenizers
from model2vec import StaticModel

OUT = Path("crates/rem-graph-embed/tests/fixtures/model2vec_parity.json")

EDGE_CASES = [
    "",
    "   \t\n ",
    "skip unchanged files",
    "getGitChangedFiles getChangedFiles",
    "HTTPServerError parse_config XMLParser my_func __init__",
    "fn main() { println!(\"hello, world\"); }",
    "Café naïve résumé Ångström façade",
    "Tiếng Việt: hàm tìm kiếm ngữ nghĩa trong đồ thị mã nguồn",
    "中文代码搜索 和 日本語のテキスト 한국어",
    "emoji 🚀🔥 and symbols ← → ≠ ≤ «quoted» “curly” — dash",
    "zero\u200bwidth\u00adsoft\ufeffbom\u0000nul\ufffdrepl",
    "İstanbul ΣΊΣΥΦΟΣ straße ﬁ ligature",
    "a [UNK] b x[UNK]y",
    "a [PAD] b a[PAD]b x.[PAD].y _[PAD] [pad]",
    "x" * 101 + " short",
    "supercalifragilisticexpialidociousXYZQWV",
    "word " * 700,
    "function " * 450,  # char cut (512 * median 7) bites before the 512-token cut
    "λ" * 5000,
    "a\u0301e\u0300o\u0308 combining marks",
    "tab\tsep\rcarriage\x0bvt\x0cff\x85nel\u2028ls\u3000ideo",
]

SOURCES = [
    "crates/rem-graph-mcp/src/engine.rs",
    "crates/rem-graph-store/src/schema.rs",
    "scripts/docs-check.py",
    "ui/src/main.ts",
    "README.md",
    "docs/README.md",
]


def source_chunks():
    for src in SOURCES:
        text = Path(src).read_text(encoding="utf-8")
        for i in range(3):
            yield text[i * 750 : (i + 1) * 750]


def main() -> None:
    m = StaticModel.from_pretrained("minishlab/potion-code-16M-v2")
    cases = []
    for text in EDGE_CASES + list(source_chunks()):
        vec = m.encode([text], max_length=None)[0].astype(np.float64)
        norm = np.linalg.norm(vec)
        if norm > 0:
            vec = vec / norm  # undo model2vec's float16 normalization error
        cases.append(
            {
                "text": text,
                "ids": m.tokenize([text], max_length=None)[0],
                "query_ids": m.tokenize([text], max_length=512)[0],
                "vec": [round(float(x), 7) for x in vec],
            }
        )
    OUT.parent.mkdir(parents=True, exist_ok=True)
    meta = {"model2vec": model2vec.__version__, "tokenizers": tokenizers.__version__}
    OUT.write_text(json.dumps({"meta": meta, "cases": cases}, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"wrote {len(cases)} cases to {OUT}")


if __name__ == "__main__":
    main()
