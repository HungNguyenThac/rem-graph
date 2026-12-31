//! Semble's hybrid search, ported from Semble 0.6.2: semantic and BM25
//! candidates, each turned into RRF scores and mixed by `alpha`
//! (`search.py`), then the file-coherence and query boosts
//! (`ranking/boosting.py`) and the path penalties with file saturation
//! (`ranking/penalties.py`). Parity with the Python package is pinned by
//! `tests/semble_rank_parity.rs`.
//!
//! Python iterates dicts in insertion order and sorts stably; this port keeps
//! the same orders. Where Semble's order comes from a hashed set (candidates
//! that share a start line), ties break on chunk index instead.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::bm25::{Bm25, Posting, split_identifier, stem, tokenize};

const RRF_K: f64 = 60.0;
const ALPHA_SYMBOL: f64 = 0.3;
const ALPHA_NL: f64 = 0.5;
const DEFINITION_BOOST: f64 = 3.0;
const EMBEDDED_SYMBOL_SCALE: f64 = 0.5;
const EMBEDDED_STEM_MIN_LEN: usize = 4;
const STEM_BOOST: f64 = 1.0;
const FILE_COHERENCE_FRAC: f64 = 0.2;
const STRONG_PENALTY: f64 = 0.3;
const MODERATE_PENALTY: f64 = 0.5;
const MILD_PENALTY: f64 = 0.7;
const SATURATION_DECAY: f64 = 0.5;
/// Candidates fetched from each channel per requested result.
const OVERFETCH: usize = 5;

const STOPWORDS: [&str; 33] = [
    "a", "an", "and", "are", "as", "at", "be", "by", "do", "does", "for", "from", "has", "have",
    "how", "if", "in", "is", "it", "not", "of", "on", "or", "the", "to", "was", "what", "when",
    "where", "which", "who", "why", "with",
];

const DEFINITION_KEYWORDS: [&str; 21] = [
    "class",
    "module",
    "defmodule",
    "def",
    "interface",
    "struct",
    "enum",
    "trait",
    "type",
    "func",
    "function",
    "object",
    "abstract class",
    "data class",
    "fn",
    "fun",
    "package",
    "namespace",
    "protocol",
    "record",
    "typedef",
];

const SQL_KEYWORDS: [&str; 4] = [
    "CREATE TABLE",
    "CREATE VIEW",
    "CREATE PROCEDURE",
    "CREATE FUNCTION",
];

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("static pattern")
}

static SYMBOL_QUERY: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        r"^(?:",
        r"[A-Za-z_][A-Za-z0-9_]*(?:(?:::|\\|->|\.)[A-Za-z_][A-Za-z0-9_]*)+",
        r"|_[A-Za-z0-9_]*",
        r"|[A-Za-z][A-Za-z0-9]*[A-Z_][A-Za-z0-9_]*",
        r"|[A-Z][A-Za-z0-9]*",
        r")$"
    ))
});
static EMBEDDED_SYMBOL: LazyLock<Regex> = LazyLock::new(|| {
    re(r"\b(?:[A-Z][a-z][a-zA-Z0-9]*[A-Z][a-zA-Z0-9]*|[a-z][a-zA-Z0-9]*[A-Z][a-zA-Z0-9]+)\b")
});
static WORD: LazyLock<Regex> = LazyLock::new(|| re(r"[a-zA-Z_][a-zA-Z0-9_]*"));
static TEST_FILE: LazyLock<Regex> = LazyLock::new(|| {
    re(concat!(
        r"(?:^|/)(?:",
        r"test_[^/]*\.py|[^/]*_test\.py|[^/]*_test\.go|[^/]*Tests?\.java|[^/]*Test\.php",
        r"|[^/]*_spec\.rb|[^/]*_test\.rb|[^/]*\.test\.[jt]sx?|[^/]*\.spec\.[jt]sx?",
        r"|[^/]*Tests?\.kt|[^/]*Spec\.kt|[^/]*Tests?\.swift|[^/]*Spec\.swift|[^/]*Tests?\.cs",
        r"|test_[^/]*\.cpp|[^/]*_test\.cpp|test_[^/]*\.c|[^/]*_test\.c",
        r"|[^/]*Spec\.scala|[^/]*Suite\.scala|[^/]*Test\.scala",
        r"|[^/]*_test\.dart|test_[^/]*\.dart",
        r"|[^/]*_spec\.lua|[^/]*_test\.lua|test_[^/]*\.lua",
        r"|test_helpers?[^/]*\.\w+",
        r")$"
    ))
});
static TEST_DIR: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?:^|/)(?:tests?|__tests__|spec|testing)(?:/|$)"));
static COMPAT_DIR: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?:^|/)(?:compat|_compat|legacy)(?:/|$)"));
static EXAMPLES_DIR: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?:^|/)(?:_?examples?|docs?_src)(?:/|$)"));

/// Where one indexed chunk lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkMeta {
    pub file_path: String,
    pub start_line: usize,
    pub end_line: usize,
}

/// Every chunk of an index with its embedding and BM25 postings, in one order:
/// the in-memory reference [`ChunkSource`]. No shipped path holds one (explore
/// reads the store on demand); the tests pin [`search_source`] and the
/// store-backed source to it.
#[derive(Default)]
pub struct SearchIndex {
    pub chunks: Vec<ChunkMeta>,
    vecs: Vec<f32>,
    dim: usize,
    bm25: Bm25,
}

impl SearchIndex {
    pub fn push(&mut self, meta: ChunkMeta, vec: &[f32], doc_len: u32, terms: &[(String, u32)]) {
        if self.chunks.is_empty() {
            self.dim = vec.len();
        }
        assert_eq!(vec.len(), self.dim, "every vector has the index's width");
        self.chunks.push(meta);
        self.vecs.extend_from_slice(vec);
        self.bm25.push(doc_len, terms);
    }

    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// Semble `search(query, top_k)` with the query's embedding already
    /// computed. `content` returns a chunk's text for the definition boosts
    /// (`None` when it cannot be read). Returns `(chunk index, score)`, best
    /// first. The in-memory index answers through [`search_source`], the same
    /// path a store-backed source takes.
    pub fn search(
        &self,
        query: &str,
        query_vec: &[f32],
        top_k: usize,
        content: &dyn Fn(usize) -> Option<String>,
    ) -> Vec<(usize, f64)> {
        search_source(self, query, query_vec, top_k, &|c| content(c.id as usize))
            .into_iter()
            .map(|(c, score)| (c.id as usize, score))
            .collect()
    }

    fn source_chunk(&self, i: usize) -> SourceChunk {
        SourceChunk {
            id: i as i64,
            order: (String::new(), 0, i as i64),
            meta: self.chunks[i].clone(),
        }
    }
}

impl ChunkSource for SearchIndex {
    fn scan(&self, query_vec: &[f32]) -> (Vec<(i64, f64)>, Corpus) {
        let corpus = Corpus {
            docs: self.chunks.len(),
            total_len: self.bm25.total_len(),
        };
        if self.dim == 0 || query_vec.len() != self.dim {
            return (Vec::new(), corpus);
        }
        let qn = norm(query_vec);
        let dense = self
            .vecs
            .chunks_exact(self.dim)
            .enumerate()
            .map(|(i, v)| (i as i64, cosine(query_vec, qn, v)))
            .collect();
        (dense, corpus)
    }

    fn postings(&self, term: &str) -> Vec<Posting> {
        self.bm25
            .postings(term)
            .iter()
            .map(|&(doc, tf)| (doc as i64, tf, self.bm25.doc_len(doc)))
            .collect()
    }

    fn chunks(&self, ids: &[i64]) -> Vec<SourceChunk> {
        ids.iter()
            .map(|&id| self.source_chunk(id as usize))
            .collect()
    }

    fn file_paths(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        self.chunks
            .iter()
            .filter(|c| seen.insert(c.file_path.as_str()))
            .map(|c| c.file_path.clone())
            .collect()
    }

    fn chunks_in(&self, paths: &[String]) -> Vec<SourceChunk> {
        let paths: HashSet<&str> = paths.iter().map(String::as_str).collect();
        (0..self.chunks.len())
            .filter(|&i| paths.contains(self.chunks[i].file_path.as_str()))
            .map(|i| self.source_chunk(i))
            .collect()
    }
}

/// One chunk as a [`ChunkSource`] hands it out. `order` is its place in the
/// source's insertion order, which every tie-break follows (Semble iterates
/// `all_chunks` in that order): `(file_path, start_line, id)` for the store,
/// the push position for an in-memory index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceChunk {
    pub id: i64,
    pub order: (String, usize, i64),
    pub meta: ChunkMeta,
}

/// The BM25 corpus: chunk count and total token length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Corpus {
    pub docs: usize,
    pub total_len: u64,
}

#[derive(Clone, Copy)]
struct MinScored(i64, f64);

impl PartialEq for MinScored {
    fn eq(&self, other: &Self) -> bool {
        self.1.total_cmp(&other.1).is_eq()
    }
}

impl Eq for MinScored {}

impl PartialOrd for MinScored {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for MinScored {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reversed so `BinaryHeap` pops the smallest score first.
        other.1.total_cmp(&self.1)
    }
}

/// Bounded top-`k` collector that retains every candidate tied at the `k`-th
/// score so downstream source-order tie-breaking produces bit-identical results
/// to scanning and sorting the entire corpus.
pub struct TopK {
    k: usize,
    heap: BinaryHeap<MinScored>,
    ties: Vec<(i64, f64)>,
}

impl TopK {
    pub fn new(k: usize) -> Self {
        Self {
            k,
            heap: BinaryHeap::with_capacity(k.min(4096)),
            ties: Vec::new(),
        }
    }

    pub fn push(&mut self, id: i64, score: f64) {
        if self.k == 0 {
            return;
        }
        if self.heap.len() < self.k {
            self.heap.push(MinScored(id, score));
            return;
        }
        let min_score = self.heap.peek().expect("non-empty heap").1;
        match score.total_cmp(&min_score) {
            Ordering::Less => {}
            Ordering::Equal => self.ties.push((id, score)),
            Ordering::Greater => {
                let displaced = self.heap.pop().expect("non-empty heap");
                self.heap.push(MinScored(id, score));
                let new_min = self.heap.peek().expect("non-empty heap").1;
                if new_min.total_cmp(&min_score).is_gt() {
                    self.ties.clear();
                } else {
                    self.ties.push((displaced.0, displaced.1));
                }
            }
        }
    }

    pub fn merge_from(&mut self, items: impl IntoIterator<Item = (i64, f64)>) {
        for (id, score) in items {
            self.push(id, score);
        }
    }

    pub fn into_vec(mut self) -> Vec<(i64, f64)> {
        self.ties.reserve(self.heap.len());
        self.ties.extend(self.heap.into_iter().map(|m| (m.0, m.1)));
        self.ties
    }
}

/// Keep the `max_k` highest-scoring entries plus every entry tied at the
/// `max_k`-th score in `O(N)` expected time, then sort only the retained prefix
/// descending by score.
fn keep_top_with_ties(scores: &mut Vec<(i64, f64)>, max_k: usize) {
    if max_k == 0 {
        scores.clear();
        return;
    }
    if scores.len() > max_k {
        let (_, nth, _) = scores.select_nth_unstable_by(max_k - 1, |a, b| b.1.total_cmp(&a.1));
        let cut = nth.1;
        scores.retain(|s| s.1.total_cmp(&cut).is_ge());
    }
    scores.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
}

/// Where a search reads its chunks, on demand: a query touches the
/// embeddings once, the postings of its own terms, and the locations of its
/// candidates, never the whole index at rest.
pub trait ChunkSource {
    /// Cosine of `query_vec` against every chunk embedding of its width, by
    /// chunk id (empty on a width mismatch), and the BM25 corpus.
    fn scan(&self, query_vec: &[f32]) -> (Vec<(i64, f64)>, Corpus);
    /// Cosine scan keeping at least the top `max_k` candidates (plus all ties
    /// at the `max_k`-th score). Implementations may stream through [`TopK`] to
    /// avoid materializing all corpus scores.
    fn scan_top(&self, query_vec: &[f32], max_k: usize) -> (Vec<(i64, f64)>, Corpus) {
        let (mut dense, corpus) = self.scan(query_vec);
        keep_top_with_ties(&mut dense, max_k);
        (dense, corpus)
    }
    /// The chunks holding `term`: `(id, tf, chunk length)`.
    fn postings(&self, term: &str) -> Vec<Posting>;
    /// The chunks with these ids.
    fn chunks(&self, ids: &[i64]) -> Vec<SourceChunk>;
    /// Every path that has chunks.
    fn file_paths(&self) -> Vec<String>;
    /// Every chunk of these paths.
    fn chunks_in(&self, paths: &[String]) -> Vec<SourceChunk>;
}

/// Semble `search(query, top_k)` over a [`ChunkSource`]: each channel's best
/// `top_k × 5` candidates, plus the chunks of the files a definition boost may
/// reach beyond them, ranked by [`rank`] in the source's order.
pub fn search_source(
    source: &dyn ChunkSource,
    query: &str,
    query_vec: &[f32],
    top_k: usize,
    content: &dyn Fn(&SourceChunk) -> Option<String>,
) -> Vec<(SourceChunk, f64)> {
    Retrieval::new_capped(source, query, query_vec, top_k).top(top_k, content)
}

/// What one query read from a [`ChunkSource`], searchable at any depth. The
/// embedding pass, the BM25 scores and the files a definition boost may reach
/// are read once, so a deeper search of the same query costs only the
/// locations of its extra candidates. [`Self::top`] answers exactly as
/// [`search_source`] does at that depth.
pub struct Retrieval<'a> {
    source: &'a dyn ChunkSource,
    query: &'a str,
    /// Each channel's scores, best first.
    dense: Vec<(i64, f64)>,
    sparse: Vec<(i64, f64)>,
    /// Every chunk located so far.
    known: HashMap<i64, SourceChunk>,
    /// The chunks of the files a definition boost may reach.
    scope: Vec<SourceChunk>,
    /// How many candidates each channel kept; `None` kept them all.
    kept: Option<usize>,
}

impl<'a> Retrieval<'a> {
    pub fn new(source: &'a dyn ChunkSource, query: &'a str, query_vec: &[f32]) -> Self {
        Self::build(source, query, query_vec, None)
    }

    /// Like [`Self::new`], bounded to callers that will never request more than
    /// `max_top_k` results; [`Self::top`] asserts it in debug builds. A scan
    /// through [`TopK`] is `O(N log k)` time and `O(k)` memory plus the ties at
    /// the `k`-th score, instead of sorting the full corpus. When every score
    /// ties (a question without one known token embeds to zero), that is the
    /// `O(N)` memory and `O(N log N)` sort of [`Self::new`], never more.
    pub fn new_capped(
        source: &'a dyn ChunkSource,
        query: &'a str,
        query_vec: &[f32],
        max_top_k: usize,
    ) -> Self {
        Self::build(source, query, query_vec, Some(max_top_k))
    }

    fn build(
        source: &'a dyn ChunkSource,
        query: &'a str,
        query_vec: &[f32],
        max_top_k: Option<usize>,
    ) -> Self {
        let max_k = max_top_k.map(|t| t.saturating_mul(OVERFETCH));
        let (mut dense, corpus) = match max_k {
            Some(k) => source.scan_top(query_vec, k),
            None => source.scan(query_vec),
        };
        let tokens = tokenize(query);
        let mut sparse = if tokens.is_empty() {
            Vec::new()
        } else {
            crate::bm25::corpus_scores(&tokens, corpus, &|t| source.postings(t))
        };
        match max_k {
            Some(k) => {
                keep_top_with_ties(&mut dense, k);
                keep_top_with_ties(&mut sparse, k);
            }
            None => {
                // Stable, so equal scores keep the order the source read them in
                // until `best` puts them in the source's own order.
                for channel in [&mut dense, &mut sparse] {
                    channel.sort_by(|a, b| b.1.total_cmp(&a.1));
                }
            }
        }
        let scope = definition_scope(query).map_or_else(Vec::new, |stem_ok| {
            let paths: Vec<String> = source
                .file_paths()
                .into_iter()
                .filter(|p| stem_ok(&file_stem(p)))
                .collect();
            if paths.is_empty() {
                Vec::new()
            } else {
                source.chunks_in(&paths)
            }
        });
        Self {
            source,
            query,
            dense,
            sparse,
            known: HashMap::new(),
            scope,
            kept: max_k,
        }
    }

    /// The best `top_k` chunks with their scores, best first.
    pub fn top(
        &mut self,
        top_k: usize,
        content: &dyn Fn(&SourceChunk) -> Option<String>,
    ) -> Vec<(SourceChunk, f64)> {
        let k = top_k.saturating_mul(OVERFETCH);
        debug_assert!(
            self.kept.is_none_or(|kept| k <= kept),
            "asked for more than `new_capped` kept"
        );
        let semantic = best(self.source, &mut self.known, &self.dense, k);
        let sparse = best(self.source, &mut self.known, &self.sparse, k);
        // `rank` reads a chunk outside both channels only through a
        // definition boost's stem rule, so the candidates and that rule's
        // files are all it needs.
        let mut working: Vec<SourceChunk> = semantic
            .iter()
            .chain(&sparse)
            .map(|(id, _)| self.known[id].clone())
            .chain(self.scope.iter().cloned())
            .collect();
        working.sort_by(|a, b| a.order.cmp(&b.order));
        working.dedup_by_key(|c| c.id);
        let local: HashMap<i64, usize> =
            working.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
        let metas: Vec<ChunkMeta> = working.iter().map(|c| c.meta.clone()).collect();
        let to_local = |channel: Vec<(i64, f64)>| -> Vec<(usize, f64)> {
            channel.into_iter().map(|(id, s)| (local[&id], s)).collect()
        };
        let (semantic, sparse) = (to_local(semantic), to_local(sparse));
        rank(&metas, &semantic, &sparse, self.query, top_k, &|i| {
            content(&working[i])
        })
        .into_iter()
        .map(|(i, score)| (working[i].clone(), score))
        .collect()
    }
}

/// The `k` best of `scores` (best first), ties in the source's order (Semble's
/// stable sort over its insertion order). Only the chunks at or above the
/// `k`-th score are looked up, and only once across calls. A chunk the source
/// does not return (a failed read) is no candidate.
fn best(
    source: &dyn ChunkSource,
    known: &mut HashMap<i64, SourceChunk>,
    scores: &[(i64, f64)],
    k: usize,
) -> Vec<(i64, f64)> {
    if k == 0 || scores.is_empty() {
        return Vec::new();
    }
    let keep = if scores.len() > k {
        let cut = scores[k - 1].1;
        scores.partition_point(|s| s.1.total_cmp(&cut).is_ge())
    } else {
        scores.len()
    };
    let mut top = scores[..keep].to_vec();
    let missing: Vec<i64> = top
        .iter()
        .map(|s| s.0)
        .filter(|id| !known.contains_key(id))
        .collect();
    if !missing.is_empty() {
        for c in source.chunks(&missing) {
            known.insert(c.id, c);
        }
    }
    top.retain(|s| known.contains_key(&s.0));
    top.sort_by(|a, b| {
        b.1.total_cmp(&a.1)
            .then_with(|| known[&a.0].order.cmp(&known[&b.0].order))
    });
    top.truncate(k);
    top
}

/// Whether a file stem is in a definition boost's reach.
pub type StemRule = Box<dyn Fn(&str) -> bool>;

/// The file-stem rule of the definition boost that reaches beyond the
/// candidates (Semble scans `all_chunks` for it), or `None` when the query
/// boosts candidates only. [`rank`] applies the same rule.
pub fn definition_scope(query: &str) -> Option<StemRule> {
    if is_symbol_query(query) {
        let symbol = extract_symbol_name(query).to_lowercase();
        return Some(Box::new(move |stem| stem_matches(stem, &symbol)));
    }
    let lowered: Vec<String> = embedded_names(query)
        .iter()
        .map(|n| n.to_lowercase())
        .collect();
    if lowered.is_empty() {
        return None;
    }
    Some(Box::new(move |stem| embedded_stem_ok(stem, &lowered)))
}

fn embedded_names(query: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for m in EMBEDDED_SYMBOL.find_iter(query) {
        if !names.iter().any(|n| n == m.as_str()) {
            names.push(m.as_str().to_string());
        }
    }
    names
}

fn embedded_stem_ok(stem: &str, lowered: &[String]) -> bool {
    let norm = stem.replace('_', "");
    lowered.iter().any(|s| {
        stem == s
            || norm == *s
            || (stem.chars().count() >= EMBEDDED_STEM_MIN_LEN && s.starts_with(stem))
            || (norm.chars().count() >= EMBEDDED_STEM_MIN_LEN && s.starts_with(&norm))
    })
}

/// Cosine of `query` (norm `qn`) and `v`, in the arithmetic every source shares.
pub fn cosine(query: &[f32], qn: f64, v: &[f32]) -> f64 {
    cosine_with_norm(query, qn, v, norm(v))
}

/// [`cosine`] for a `v` whose norm `vn` is already known: the same value, to
/// the bit, without computing the norm again for every query.
pub fn cosine_with_norm(query: &[f32], qn: f64, v: &[f32], vn: f64) -> f64 {
    let denom = qn * vn;
    let dot: f64 = v.iter().zip(query).map(|(a, b)| f64::from(a * b)).sum();
    if denom > 0.0 { dot / denom } else { 0.0 }
}

pub fn norm(v: &[f32]) -> f64 {
    v.iter().map(|x| f64::from(x * x)).sum::<f64>().sqrt()
}

/// Scores in Python dict order: insertion order is kept, lookups are hashed.
#[derive(Default)]
struct Scores {
    order: Vec<usize>,
    score: HashMap<usize, f64>,
}

impl Scores {
    fn set(&mut self, chunk: usize, value: f64) {
        if self.score.insert(chunk, value).is_none() {
            self.order.push(chunk);
        }
    }

    fn add(&mut self, chunk: usize, value: f64) {
        *self.score.get_mut(&chunk).expect("known chunk") += value;
    }

    fn get(&self, chunk: usize) -> Option<f64> {
        self.score.get(&chunk).copied()
    }

    fn max(&self) -> f64 {
        self.order
            .iter()
            .map(|c| self.score[c])
            .fold(f64::NEG_INFINITY, f64::max)
    }

    fn items(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.order.iter().map(|&c| (c, self.score[&c]))
    }
}

/// `_rrf_scores`: 1 / (60 + rank), rank 1 for the highest raw score.
fn rrf(scores: &[(usize, f64)]) -> HashMap<usize, f64> {
    let mut ranked: Vec<(usize, f64)> = scores.to_vec();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranked
        .iter()
        .enumerate()
        .map(|(rank, &(chunk, _))| (chunk, 1.0 / (RRF_K + rank as f64 + 1.0)))
        .collect()
}

/// Everything `search` does after retrieval: RRF mix, boosts, penalties,
/// saturation. `semantic` and `bm25` are each channel's candidates in the
/// order the channel returned them.
pub fn rank(
    chunks: &[ChunkMeta],
    semantic: &[(usize, f64)],
    bm25: &[(usize, f64)],
    query: &str,
    top_k: usize,
    content: &dyn Fn(usize) -> Option<String>,
) -> Vec<(usize, f64)> {
    // No embeddings (no model, or chunks cut without one): Semble's BM25 mode,
    // `alpha=0.0` with the ranking stack (`ablations.py` "semble-bm25").
    // A query of codes only (`MAP-REG-01`) is lexical too: the embedding knows
    // nothing of a code, and its half of the mix outranks the one chunk that
    // holds it.
    let codes_only = is_code_query(query);
    let alpha = if semantic.is_empty() || codes_only {
        0.0
    } else {
        resolve_alpha(query)
    };
    let (sem, sparse) = (rrf(semantic), rrf(bm25));
    let mut candidates: Vec<usize> = sem.keys().chain(sparse.keys()).copied().collect();
    candidates.sort_unstable_by_key(|&c| (chunks[c].start_line, c));
    candidates.dedup();
    let mut combined = Scores::default();
    for c in candidates {
        let score = alpha * sem.get(&c).copied().unwrap_or(0.0)
            + (1.0 - alpha) * sparse.get(&c).copied().unwrap_or(0.0);
        if score != 0.0 {
            combined.set(c, score);
        }
    }
    if combined.order.is_empty() {
        return Vec::new();
    }
    boost_multi_chunk_files(&mut combined, chunks);
    let mut texts = ContentCache {
        content,
        cache: HashMap::new(),
    };
    apply_query_boost(&mut combined, query, chunks, &mut texts);
    // Test IDs live in tests: the test-path penalty would bury the exact hit.
    rerank_topk(&combined, chunks, top_k, alpha < 1.0 && !codes_only)
}

/// Whether every word of the query is a hyphenated code (`MAP-REG-01`,
/// `TX-12 TX-13`), as [`crate::bm25::code_tokens`] reads one.
pub fn is_code_query(query: &str) -> bool {
    let words: Vec<&str> = query.split_whitespace().collect();
    !words.is_empty()
        && words.iter().all(|w| {
            crate::bm25::code_tokens(w).count() == 1
                && !w.contains(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        })
}

/// `resolve_alpha` with no explicit alpha.
pub fn resolve_alpha(query: &str) -> f64 {
    if is_symbol_query(query) {
        ALPHA_SYMBOL
    } else {
        ALPHA_NL
    }
}

/// Whether the whole query is a bare or namespace-qualified identifier.
pub fn is_symbol_query(query: &str) -> bool {
    SYMBOL_QUERY.is_match(query.trim())
}

fn boost_multi_chunk_files(scores: &mut Scores, chunks: &[ChunkMeta]) {
    let max_score = scores.max();
    if max_score == 0.0 {
        return;
    }
    let mut file_order: Vec<&str> = Vec::new();
    let mut file_sum: HashMap<&str, f64> = HashMap::new();
    let mut best: HashMap<&str, usize> = HashMap::new();
    for (chunk, score) in scores.items() {
        let path = chunks[chunk].file_path.as_str();
        match file_sum.get_mut(path) {
            Some(sum) => *sum += score,
            None => {
                file_order.push(path);
                file_sum.insert(path, score);
            }
        }
        if best.get(path).is_none_or(|&b| score > scores.score[&b]) {
            best.insert(path, chunk);
        }
    }
    let max_file_sum = file_sum.values().copied().fold(f64::NEG_INFINITY, f64::max);
    let unit = max_score * FILE_COHERENCE_FRAC;
    for path in file_order {
        scores.add(best[path], unit * file_sum[path] / max_file_sum);
    }
}

struct ContentCache<'a> {
    content: &'a dyn Fn(usize) -> Option<String>,
    cache: HashMap<usize, Option<String>>,
}

impl ContentCache<'_> {
    fn get(&mut self, chunk: usize) -> Option<&str> {
        let content = self.content;
        self.cache
            .entry(chunk)
            .or_insert_with(|| content(chunk))
            .as_deref()
    }
}

fn apply_query_boost(
    scores: &mut Scores,
    query: &str,
    chunks: &[ChunkMeta],
    texts: &mut ContentCache<'_>,
) {
    let max_score = scores.max();
    if is_symbol_query(query) {
        boost_symbol_definitions(scores, query, max_score, chunks, texts);
    } else {
        boost_stem_matches(scores, query, max_score, chunks);
        boost_embedded_symbols(scores, query, max_score, chunks, texts);
    }
}

fn extract_symbol_name(query: &str) -> &str {
    for sep in ["::", "\\", "->", "."] {
        if let Some((_, last)) = query.rsplit_once(sep) {
            return last;
        }
    }
    query.trim()
}

/// `(general, sql)` definition patterns for `name`. Python's `(?<=\s)`
/// lookbehind becomes a consumed `\s`: the patterns are only tested for a
/// match, never for its span.
fn definition_patterns(name: &str) -> (Regex, Regex) {
    let alternation = |words: &[&str]| {
        words
            .iter()
            .map(|w| regex::escape(w))
            .collect::<Vec<_>>()
            .join("|")
    };
    let suffix = format!(
        r")\s+(?:[A-Za-z_][A-Za-z0-9_]*(?:\.|::))*{}(?:\s|[<({{:\[;]|$)",
        regex::escape(name)
    );
    (
        re(&format!(
            r"(?m)(?:^|\s)(?:{}{suffix}",
            alternation(&DEFINITION_KEYWORDS)
        )),
        re(&format!(
            r"(?mi)(?:^|\s)(?:{}{suffix}",
            alternation(&SQL_KEYWORDS)
        )),
    )
}

fn stem_matches(stem: &str, name: &str) -> bool {
    let norm = stem.replace('_', "");
    stem == name
        || norm == name
        || stem.trim_end_matches('s') == name
        || norm.trim_end_matches('s') == name
}

/// `Path(file_path).stem.lower()`.
fn file_stem(file_path: &str) -> String {
    stem(file_path.rsplit('/').next().unwrap_or("")).to_lowercase()
}

/// `Path(file_path).parent.name`, or `""` for a top-level file.
fn parent_name(file_path: &str) -> &str {
    let mut parts = file_path.rsplit('/').filter(|p| !p.is_empty());
    parts.next();
    parts.next().unwrap_or("")
}

fn boost_definitions(
    scores: &mut Scores,
    names: &[String],
    unit: f64,
    chunks: &[ChunkMeta],
    texts: &mut ContentCache<'_>,
    stem_ok: &dyn Fn(&str) -> bool,
) {
    let patterns: Vec<(Regex, Regex)> = names.iter().map(|n| definition_patterns(n)).collect();
    let lowered: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let mut tier = |chunk: usize| -> f64 {
        let Some(text) = texts.get(chunk) else {
            return 0.0;
        };
        if !patterns
            .iter()
            .any(|(g, s)| g.is_match(text) || s.is_match(text))
        {
            return 0.0;
        }
        let stem = file_stem(&chunks[chunk].file_path);
        unit * if lowered.iter().any(|n| stem_matches(&stem, n)) {
            1.5
        } else {
            1.0
        }
    };
    for chunk in scores.order.clone() {
        let t = tier(chunk);
        if t != 0.0 {
            scores.add(chunk, t);
        }
    }
    for (chunk, meta) in chunks.iter().enumerate() {
        if !stem_ok(&file_stem(&meta.file_path)) || scores.get(chunk).is_some() {
            continue;
        }
        let t = tier(chunk);
        if t != 0.0 {
            scores.set(chunk, t);
        }
    }
}

fn boost_symbol_definitions(
    scores: &mut Scores,
    query: &str,
    max_score: f64,
    chunks: &[ChunkMeta],
    texts: &mut ContentCache<'_>,
) {
    let symbol = extract_symbol_name(query);
    let mut names = vec![symbol.to_string()];
    if symbol != query.trim() {
        names.push(query.trim().to_string());
    }
    let symbol_lower = symbol.to_lowercase();
    boost_definitions(
        scores,
        &names,
        max_score * DEFINITION_BOOST,
        chunks,
        texts,
        &|stem| stem_matches(stem, &symbol_lower),
    );
}

fn boost_embedded_symbols(
    scores: &mut Scores,
    query: &str,
    max_score: f64,
    chunks: &[ChunkMeta],
    texts: &mut ContentCache<'_>,
) {
    let names = embedded_names(query);
    if names.is_empty() {
        return;
    }
    let lowered: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let stem_ok = |stem: &str| embedded_stem_ok(stem, &lowered);
    boost_definitions(
        scores,
        &names,
        max_score * DEFINITION_BOOST * EMBEDDED_SYMBOL_SCALE,
        chunks,
        texts,
        &stem_ok,
    );
}

fn count_keyword_matches(keywords: &HashSet<String>, parts: &HashSet<String>) -> usize {
    let mut n = keywords.intersection(parts).count();
    for keyword in keywords.difference(parts) {
        if parts.iter().any(|part| {
            let (short, long) = if keyword.chars().count() <= part.chars().count() {
                (keyword, part)
            } else {
                (part, keyword)
            };
            short.chars().count() >= 3 && long.starts_with(short.as_str())
        }) {
            n += 1;
        }
    }
    n
}

fn boost_stem_matches(scores: &mut Scores, query: &str, max_score: f64, chunks: &[ChunkMeta]) {
    let keywords: HashSet<String> = WORD
        .find_iter(query)
        .map(|m| m.as_str())
        .filter(|w| w.chars().count() > 2)
        .map(str::to_lowercase)
        .filter(|w| !STOPWORDS.contains(&w.as_str()))
        .collect();
    if keywords.is_empty() {
        return;
    }
    let boost = max_score * STEM_BOOST;
    let mut path_parts: HashMap<&str, HashSet<String>> = HashMap::new();
    for chunk in scores.order.clone() {
        let path = chunks[chunk].file_path.as_str();
        let parts = path_parts.entry(path).or_insert_with(|| {
            let name = path.rsplit('/').next().unwrap_or("");
            let mut parts: HashSet<String> = split_identifier(stem(name)).into_iter().collect();
            let parent = parent_name(path);
            if !parent.is_empty() && !matches!(parent, "." | "/" | "..") {
                parts.extend(split_identifier(parent));
            }
            parts
        });
        let n = count_keyword_matches(&keywords, parts);
        if n > 0 {
            let ratio = n as f64 / keywords.len() as f64;
            if ratio >= 0.10 {
                scores.add(chunk, boost * ratio);
            }
        }
    }
}

/// `_file_path_penalty`: the product of every penalty the path earns.
pub fn file_path_penalty(file_path: &str) -> f64 {
    let normalised = file_path.replace('\\', "/");
    let mut penalty = 1.0;
    if TEST_FILE.is_match(&normalised) || TEST_DIR.is_match(&normalised) {
        penalty *= STRONG_PENALTY;
    }
    let name = file_path.rsplit(['/', '\\']).next().unwrap_or("");
    if matches!(name, "__init__.py" | "package-info.java") {
        penalty *= MODERATE_PENALTY;
    }
    if COMPAT_DIR.is_match(&normalised) {
        penalty *= STRONG_PENALTY;
    }
    if EXAMPLES_DIR.is_match(&normalised) {
        penalty *= STRONG_PENALTY;
    }
    if normalised.ends_with(".d.ts") {
        penalty *= MILD_PENALTY;
    }
    penalty
}

fn rerank_topk(
    scores: &Scores,
    chunks: &[ChunkMeta],
    top_k: usize,
    penalise_paths: bool,
) -> Vec<(usize, f64)> {
    let mut ranked: Vec<(usize, f64)> = scores
        .items()
        .map(|(c, s)| {
            let p = if penalise_paths {
                file_path_penalty(&chunks[c].file_path)
            } else {
                1.0
            };
            (c, s * p)
        })
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut per_file: HashMap<&str, i32> = HashMap::new();
    let mut selected: Vec<(f64, usize)> = Vec::new();
    let mut min_selected = f64::INFINITY;
    for (chunk, score) in ranked {
        if selected.len() >= top_k && score <= min_selected {
            break;
        }
        let path = chunks[chunk].file_path.as_str();
        let already = per_file.get(path).copied().unwrap_or(0);
        let eff = if already >= 1 {
            score * SATURATION_DECAY.powi(already)
        } else {
            score
        };
        selected.push((eff, chunk));
        per_file.insert(path, already + 1);
        if selected.len() >= top_k {
            min_selected = selected.iter().map(|s| s.0).fold(f64::INFINITY, f64::min);
        }
    }
    selected.sort_by(|a, b| b.0.total_cmp(&a.0));
    selected.truncate(top_k);
    selected.into_iter().map(|(s, c)| (c, s)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No embeddings: Semble's BM25 mode (`alpha=0.0`), so BM25 carries the
    /// whole score instead of the half it gets beside a dense channel.
    #[test]
    fn without_embeddings_bm25_carries_the_whole_score() {
        let meta = |path: &str| ChunkMeta {
            file_path: path.into(),
            start_line: 1,
            end_line: 2,
        };
        let chunks = [meta("src/x.rs"), meta("src/y.rs")];
        let score_of_x = |semantic: &[(usize, f64)]| {
            rank(&chunks, semantic, &[(0, 3.0)], "zzz qqq", 5, &|_| None)
                .into_iter()
                .find(|(c, _)| *c == 0)
                .unwrap()
                .1
        };
        let bm25_only = score_of_x(&[]);
        let hybrid = score_of_x(&[(1, 1.0)]);
        assert!(
            (bm25_only / hybrid - 2.0).abs() < 1e-9,
            "{bm25_only} vs {hybrid}"
        );
    }

    #[test]
    fn penalties_multiply() {
        assert_eq!(file_path_penalty("src/main.rs"), 1.0);
        assert_eq!(file_path_penalty("tests/test_a.py"), 0.3);
        assert!((file_path_penalty("legacy/tests/__init__.py") - 0.3 * 0.5 * 0.3).abs() < 1e-12);
        assert_eq!(file_path_penalty("types/index.d.ts"), 0.7);
    }

    #[test]
    fn code_queries() {
        for q in ["MAP-REG-01", " TX-12 TX-13 ", "err-auth-2"] {
            assert!(is_code_query(q), "{q}");
        }
        for q in [
            "",
            "MAP-REG-01 registry",
            "lesson-renderer",
            "FOO_BAR",
            "MAP-REG-01,",
        ] {
            assert!(!is_code_query(q), "{q}");
        }
    }

    #[test]
    fn symbol_queries() {
        for q in ["Foo", "foo_bar", "a::b", "_x", "getX", " Client "] {
            assert!(is_symbol_query(q), "{q}");
        }
        for q in ["session", "skip unchanged files", "foo bar"] {
            assert!(!is_symbol_query(q), "{q}");
        }
    }

    #[test]
    fn definition_patterns_follow_semble() {
        let (g, s) = definition_patterns("Router");
        assert!(g.is_match("defmodule Phoenix.Router do"));
        assert!(g.is_match("  class Router(Base):"));
        assert!(!g.is_match("class RouterX:"));
        assert!(!g.is_match("Class Router"));
        assert!(s.is_match("create table Router ("));
    }

    #[test]
    fn top_k_preserves_boundary_ties_and_matches_full_sort() {
        let data = vec![
            (1, 0.5),
            (2, 0.5),
            (3, 0.5),
            (4, 0.2),
            (5, 0.8),
            (6, 0.5),
            (7, 0.9),
            (8, 0.8),
            (9, 0.1),
            (10, 0.8),
        ];
        for k in [0, 1, 2, 3, 4, 5, 10, 20] {
            let mut single = TopK::new(k);
            for &(id, score) in &data {
                single.push(id, score);
            }
            let mut split_a = TopK::new(k);
            let mut split_b = TopK::new(k);
            for &(id, score) in &data[..5] {
                split_a.push(id, score);
            }
            for &(id, score) in &data[5..] {
                split_b.push(id, score);
            }
            let mut merged = TopK::new(k);
            merged.merge_from(split_a.into_vec());
            merged.merge_from(split_b.into_vec());

            let mut expected = data.clone();
            keep_top_with_ties(&mut expected, k);
            let mut got_single = single.into_vec();
            let mut got_merged = merged.into_vec();
            for v in [&mut expected, &mut got_single, &mut got_merged] {
                v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            }
            assert_eq!(got_single, expected, "k={k}");
            assert_eq!(got_merged, expected, "merged k={k}");
        }
    }
}
