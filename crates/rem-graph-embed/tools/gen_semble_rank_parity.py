"""Regenerate tests/fixtures/semble_rank_parity.json from the real Semble.

Runs Semble's own post-retrieval code (the tail of `semble.search.search`:
RRF mix, `boost_multi_chunk_files`, `apply_query_boost`, `rerank_topk`) on
fixed chunks and channel scores. Retrieval itself (cosine, BM25) is pinned by
the model2vec and BM25 parity fixtures. Run from the repository root:

    ~/.local/share/uv/tools/semble/bin/python -I crates/rem-graph-embed/tools/gen_semble_rank_parity.py
"""

import json
import random
from pathlib import Path

from semble.ranking import apply_query_boost, boost_multi_chunk_files, rerank_topk, resolve_alpha
from semble.search import _rrf_scores
from semble.types import Chunk

OUT = Path("crates/rem-graph-embed/tests/fixtures/semble_rank_parity.json")

# (path, content). Start lines are made unique below: Semble orders candidates
# by start line through a hashed set, so a shared start line has no fixed order.
CHUNKS = [
    ("src/auth/session.py", "class SessionStore:\n    def save(self, session):\n        pass"),
    ("src/auth/session.py", "def load_session(key):\n    return SessionStore().get(key)"),
    ("tests/test_session.py", "def test_session_roundtrip():\n    SessionStore().save(1)"),
    ("src/compat/old_session.py", "def legacy_session():\n    pass"),
    ("pkg/__init__.py", "from .session import SessionStore"),
    ("types/index.d.ts", "export interface SessionOptions { ttl: number }"),
    ("examples/demo.ts", "const s = new StateManager();"),
    ("src/state.ts", "export class StateManager {\n  persist() {}\n}"),
    ("src/state_utils.ts", "function helper() { return new StateManager(); }"),
    ("lib/router.ex", "defmodule Phoenix.Router do\n  def call(conn), do: conn\nend"),
    ("lib/plug.ex", "defmodule Phoenix.Plug do\nend"),
    ("db/schema.sql", "create table users (\n  id integer primary key\n);"),
    ("src/user_service.go", "func (s *UserService) Get(id int) User {\n\treturn s.db.Find(id)\n}"),
    ("src/dependencies/resolver.rs", "pub struct DependencyResolver;\nfn resolve() {}"),
    ("src/dependencies/resolver.rs", "impl DependencyResolver {\n    fn graph(&self) {}\n}"),
    ("src/dependencies/resolver.rs", "fn cycles() {}"),
    ("legacy/tests/__init__.py", "x = 1"),
    ("src/config/Config.java", "public class Config {\n  int port;\n}"),
    ("src/config/ConfigTest.java", "class ConfigTest { void t() { new Config(); } }"),
    ("docs_src/guide.py", "def guide(): pass"),
]

QUERIES = [
    "session handling",
    "StateManager",
    "Phoenix.Router",
    "how does StateManager persist sessions",
    "users table",
    "dependency resolution cycles",
    "Config",
    "UserService",
    "load the user from the db",
    "a an the",
    "_private",
    "users",
]


def chunks():
    out, line = [], 1
    for path, content in CHUNKS:
        n = content.count("\n") + 1
        out.append(Chunk(content=content, file_path=path, start_line=line, end_line=line + n - 1))
        line += n + 3
    return out


def rank(all_chunks, semantic, bm25, query, top_k):
    """`semble.search.search` from the RRF step on, verbatim."""
    alpha_weight = resolve_alpha(query, None)
    normalized_semantic = _rrf_scores(semantic)
    normalized_bm25 = _rrf_scores(bm25)
    all_candidates = sorted({*normalized_semantic, *normalized_bm25}, key=lambda c: c.start_line)
    combined = {
        c: alpha_weight * normalized_semantic.get(c, 0.0) + (1.0 - alpha_weight) * normalized_bm25.get(c, 0.0)
        for c in all_candidates
    }
    combined = {c: s for c, s in combined.items() if s}
    boost_multi_chunk_files(combined)
    combined = apply_query_boost(combined, query, all_chunks)
    return rerank_topk(combined, top_k, penalise_paths=alpha_weight < 1.0)


def main():
    rng = random.Random(7)
    all_chunks = chunks()
    index = {c: i for i, c in enumerate(all_chunks)}
    cases = []
    for query in QUERIES:
        for top_k in (3, 8):
            picks = rng.sample(range(len(all_chunks)), rng.randint(4, 12))
            semantic = {all_chunks[i]: rng.uniform(-0.2, 0.9) for i in picks}
            sparse_picks = rng.sample(range(len(all_chunks)), rng.randint(0, 8))
            bm25 = {all_chunks[i]: rng.uniform(0.1, 12.0) for i in sparse_picks}
            ranked = rank(all_chunks, semantic, bm25, query, top_k)
            cases.append(
                {
                    "query": query,
                    "top_k": top_k,
                    "semantic": [[index[c], s] for c, s in semantic.items()],
                    "bm25": [[index[c], s] for c, s in bm25.items()],
                    "ranked": [[index[c], s] for c, s in ranked],
                }
            )
    data = {
        "chunks": [
            {"path": c.file_path, "content": c.content, "start": c.start_line, "end": c.end_line}
            for c in all_chunks
        ],
        "cases": cases,
    }
    OUT.write_text(json.dumps(data, indent=1) + "\n")


if __name__ == "__main__":
    main()
