//! `SearchIndex::search` reads its candidates through `search_source`, the
//! path a store-backed source takes (T6: the index is read on demand, never
//! held whole in memory). This pins it to the whole-index retrieval it
//! replaced: every chunk scored in both channels, the best `top_k × 5` of each
//! by score with ties in push order, then `rank` over every chunk. The corpus
//! is built for ties: duplicate chunks in several files, pushed out of path
//! order, and queries that trigger the definition boosts reaching beyond the
//! candidates.

use rem_graph_embed::bm25::{Bm25, Posting, enrich_for_bm25, tokenize};
use rem_graph_embed::search::{
    ChunkMeta, ChunkSource, Corpus, Retrieval, SearchIndex, SourceChunk, cosine, norm, rank,
    search_source,
};

const OVERFETCH: usize = 5;

struct Chunk {
    path: &'static str,
    start: usize,
    text: &'static str,
    vec: [f32; 4],
}

const CORPUS: &[Chunk] = &[
    Chunk {
        path: "src/zeta/cache.py",
        start: 1,
        text: "def evict(entry):\n    return entry",
        vec: [1.0, 0.0, 0.0, 0.0],
    },
    Chunk {
        path: "src/alpha/cache.py",
        start: 1,
        text: "def evict(entry):\n    return entry",
        vec: [1.0, 0.0, 0.0, 0.0],
    },
    Chunk {
        path: "src/mid/cache.py",
        start: 9,
        text: "def evict(entry):\n    return entry",
        vec: [1.0, 0.0, 0.0, 0.0],
    },
    Chunk {
        path: "src/mid/cache.py",
        start: 1,
        text: "class LruCache:\n    def get(self, key): pass",
        vec: [0.5, 0.5, 0.0, 0.0],
    },
    Chunk {
        path: "src/lru_cache.py",
        start: 3,
        text: "class LruCache:\n    size = 0",
        vec: [0.0, 1.0, 0.0, 0.0],
    },
    Chunk {
        path: "tests/test_cache.py",
        start: 1,
        text: "def test_evict():\n    evict(None)",
        vec: [1.0, 0.0, 0.0, 0.0],
    },
    Chunk {
        path: "src/evict.py",
        start: 5,
        text: "EVICT_LIMIT = 10\n\ndef evict_all(): pass",
        vec: [0.0, 0.0, 1.0, 0.0],
    },
    Chunk {
        path: "src/other.py",
        start: 2,
        text: "def unrelated(): pass",
        vec: [0.0, 0.0, 0.0, 1.0],
    },
    Chunk {
        path: "src/alpha/cache.py",
        start: 20,
        text: "def evict(entry):\n    return entry",
        vec: [1.0, 0.0, 0.0, 0.0],
    },
    // Reached only by the symbol-definition boost: its stem normalizes to
    // `evict`, it is long (low BM25) and orthogonal (cosine 0), so with
    // `top_k = 1` it is in neither channel's best five.
    Chunk {
        path: "lib/e_vict.py",
        start: 40,
        text: "# notes notes notes notes notes notes notes notes notes notes notes notes\n# more more more more more more more more more more more more more\ndef evict(x): pass",
        vec: [0.0, 0.0, 0.0, 1.0],
    },
    // `purgeItems` is only called in six short chunks that fill both channels' best
    // five for `top_k = 1`; its one definition is in a long chunk of a file
    // whose stem normalizes to `purgeitems`, reachable only through the boost.
    Chunk {
        path: "src/a.py",
        start: 1,
        text: "kept = purgeItems(items)",
        vec: [0.0, 0.0, 1.0, 0.0],
    },
    Chunk {
        path: "src/b.py",
        start: 1,
        text: "kept = purgeItems(items)",
        vec: [0.0, 0.0, 1.0, 0.0],
    },
    Chunk {
        path: "src/c.py",
        start: 1,
        text: "kept = purgeItems(items)",
        vec: [0.0, 0.0, 1.0, 0.0],
    },
    Chunk {
        path: "src/d.py",
        start: 1,
        text: "kept = purgeItems(items)",
        vec: [0.0, 0.0, 1.0, 0.0],
    },
    Chunk {
        path: "src/e.py",
        start: 1,
        text: "kept = purgeItems(items)",
        vec: [0.0, 0.0, 1.0, 0.0],
    },
    Chunk {
        path: "src/f.py",
        start: 1,
        text: "kept = purgeItems(items)",
        vec: [0.0, 0.0, 1.0, 0.0],
    },
    Chunk {
        path: "lib/p_urgeitems.py",
        start: 7,
        text: "# notes notes notes notes notes notes notes notes notes notes notes notes\n# more more more more more more more more more more more more more\ndef purgeItems(items):\n    return []",
        vec: [0.0, 0.0, 0.0, 1.0],
    },
];

fn index() -> SearchIndex {
    let mut index = SearchIndex::default();
    for c in CORPUS {
        let terms = tokenize(&enrich_for_bm25(c.text, c.path));
        let mut counts: Vec<(String, u32)> = Vec::new();
        for t in &terms {
            match counts.iter_mut().find(|(k, _)| k == t) {
                Some((_, n)) => *n += 1,
                None => counts.push((t.clone(), 1)),
            }
        }
        let meta = ChunkMeta {
            file_path: c.path.into(),
            start_line: c.start,
            end_line: c.start + c.text.lines().count() - 1,
        };
        index.push(meta, &c.vec, terms.len() as u32, &counts);
    }
    index
}

/// The retrieval `search` used before `search_source`: whole-index channels.
fn whole_index(query: &str, query_vec: &[f32], top_k: usize) -> Vec<(usize, f64)> {
    let k = top_k * OVERFETCH;
    let qn = norm(query_vec);
    let mut semantic: Vec<(usize, f64)> = CORPUS
        .iter()
        .enumerate()
        .map(|(i, c)| (i, cosine(query_vec, qn, &c.vec)))
        .collect();
    semantic.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    semantic.truncate(k);
    let mut bm25 = Bm25::default();
    for c in CORPUS {
        bm25.add(&tokenize(&enrich_for_bm25(c.text, c.path)));
    }
    let tokens = tokenize(query);
    let mut sparse: Vec<(usize, f64)> = if tokens.is_empty() {
        Vec::new()
    } else {
        bm25.scores(&tokens).into_iter().enumerate().collect()
    };
    sparse.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    sparse.truncate(k);
    sparse.retain(|&(_, s)| s > 0.0);
    let metas: Vec<ChunkMeta> = (0..CORPUS.len()).map(meta).collect();
    rank(&metas, &semantic, &sparse, query, top_k, &|i| {
        Some(CORPUS[i].text.into())
    })
}

fn meta(i: usize) -> ChunkMeta {
    let c = &CORPUS[i];
    ChunkMeta {
        file_path: c.path.into(),
        start_line: c.start,
        end_line: c.start + c.text.lines().count() - 1,
    }
}

#[test]
fn reading_on_demand_ranks_exactly_as_the_whole_index() {
    let index = index();
    let queries: &[(&str, [f32; 4])] = &[
        ("evict", [1.0, 0.0, 0.0, 0.0]),
        ("LruCache", [0.0, 1.0, 0.0, 0.0]),
        ("cache.LruCache", [0.5, 0.5, 0.0, 0.0]),
        (
            "how are entries evicted from the cache",
            [1.0, 0.1, 0.0, 0.0],
        ),
        ("where does LruCache evict entries", [0.7, 0.7, 0.0, 0.0]),
        ("unrelated words only", [0.0, 0.0, 0.0, 1.0]),
        ("purgeItems", [0.0, 0.0, 1.0, 0.0]),
        ("", [1.0, 0.0, 0.0, 0.0]),
    ];
    for &(query, vec) in queries {
        for top_k in [1, 2, 8] {
            let got = index.search(query, &vec, top_k, &|i| Some(CORPUS[i].text.into()));
            assert_eq!(
                got,
                whole_index(query, &vec, top_k),
                "{query:?} top_k={top_k}"
            );
        }
    }
    let top = index.search("purgeItems", &[0.0, 0.0, 1.0, 0.0], 1, &|i| {
        Some(CORPUS[i].text.into())
    });
    assert_eq!(
        CORPUS[top[0].0].path, "lib/p_urgeitems.py",
        "the definition outside both channels is reached through the boost"
    );
    // A query vector of another width leaves BM25 alone, as before.
    let got = index.search("evict", &[1.0, 0.0], 8, &|i| Some(CORPUS[i].text.into()));
    assert!(!got.is_empty());
}

/// The index behind a source that counts its embedding passes and can fail
/// its location reads (returning none of the chunks asked for, as a store
/// does when a read errors mid-query).
struct Probed {
    index: SearchIndex,
    scans: std::cell::Cell<usize>,
    locates: bool,
}

impl ChunkSource for Probed {
    fn scan(&self, query_vec: &[f32]) -> (Vec<(i64, f64)>, Corpus) {
        self.scans.set(self.scans.get() + 1);
        self.index.scan(query_vec)
    }
    fn postings(&self, term: &str) -> Vec<Posting> {
        self.index.postings(term)
    }
    fn chunks(&self, ids: &[i64]) -> Vec<SourceChunk> {
        if self.locates {
            self.index.chunks(ids)
        } else {
            Vec::new()
        }
    }
    fn file_paths(&self) -> Vec<String> {
        self.index.file_paths()
    }
    fn chunks_in(&self, paths: &[String]) -> Vec<SourceChunk> {
        self.index.chunks_in(paths)
    }
}

fn probed(locates: bool) -> Probed {
    Probed {
        index: index(),
        scans: std::cell::Cell::new(0),
        locates,
    }
}

/// A candidate the source cannot locate is no candidate: the search answers
/// with what it could read instead of panicking, so explore keeps the graph
/// path.
#[test]
fn candidates_the_source_cannot_locate_are_dropped() {
    let got = search_source(&probed(false), "evict", &[1.0, 0.0, 0.0, 0.0], 8, &|_| None);
    assert!(got.is_empty(), "{got:?}");
}

/// Explore searches one query at two depths. The second depth reuses the
/// first one's embedding pass (the costly read: every stored vector) and
/// answers exactly as a search started at that depth.
#[test]
fn a_deeper_search_of_one_query_scans_the_embeddings_once() {
    let text = |c: &SourceChunk| Some(CORPUS[c.id as usize].text.to_string());
    for (query, vec) in [
        ("evict", [1.0, 0.0, 0.0, 0.0]),
        ("purgeItems", [0.0, 0.0, 1.0, 0.0]),
        ("where does LruCache evict entries", [0.7, 0.7, 0.0, 0.0]),
    ] {
        let source = probed(true);
        let mut retrieval = Retrieval::new(&source, query, &vec);
        for top_k in [1, 8, 2] {
            assert_eq!(
                retrieval.top(top_k, &text),
                search_source(&probed(true), query, &vec, top_k, &text),
                "{query:?} top_k={top_k}"
            );
        }
        assert_eq!(source.scans.get(), 1, "{query:?}");
    }
}
