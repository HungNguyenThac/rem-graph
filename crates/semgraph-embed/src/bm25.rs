//! Semble's sparse channel, ported verbatim: identifier tokenization
//! (`semble/tokens.py`), path enrichment (`index/sparse.py:enrich_for_bm25`)
//! and BM25 with k1 = 1.5, b = 0.75 (`index/bm25.py`). Parity with the Python
//! package is pinned by `tests/semble_bm25_parity.rs`.

use std::collections::HashMap;

const K1: f64 = 1.5;
const B: f64 = 0.75;

/// `re.findall(r"[a-zA-Z_][a-zA-Z0-9_]*", text)`, each expanded by
/// [`split_identifier`].
pub fn tokenize(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_alphabetic() || b[i] == b'_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.extend(split_identifier(&text[start..i]));
        } else {
            i += 1;
        }
    }
    out
}

/// The lowercased identifier, followed by its snake_case or camelCase parts
/// when there are at least two.
pub fn split_identifier(token: &str) -> Vec<String> {
    let lower = token.to_ascii_lowercase();
    let parts: Vec<String> = if token.contains('_') {
        lower
            .split('_')
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect()
    } else {
        camel_parts(token.as_bytes())
            // ASCII by construction: `tokenize` only passes [A-Za-z0-9_] runs.
            .map(|p| std::str::from_utf8(p).unwrap().to_ascii_lowercase())
            .collect()
    };
    if parts.len() >= 2 {
        std::iter::once(lower).chain(parts).collect()
    } else {
        vec![lower]
    }
}

/// `re.findall(r"[A-Z]+(?=[A-Z][a-z])|[A-Z]?[a-z]+|[A-Z]+|[0-9]+", token)`
/// on an ASCII identifier.
fn camel_parts(s: &[u8]) -> impl Iterator<Item = &[u8]> {
    let run =
        |from: usize, f: fn(&u8) -> bool| from + s[from..].iter().take_while(|c| f(c)).count();
    let mut i = 0;
    std::iter::from_fn(move || {
        while i < s.len() {
            let start = i;
            let upper_end = run(i, u8::is_ascii_uppercase);
            i = if upper_end - start >= 2 && s.get(upper_end).is_some_and(u8::is_ascii_lowercase) {
                upper_end - 1 // [A-Z]+(?=[A-Z][a-z]): leave the last capital for the next word
            } else if s[i].is_ascii_lowercase() {
                run(i, u8::is_ascii_lowercase)
            } else if s[i].is_ascii_uppercase() && s.get(i + 1).is_some_and(u8::is_ascii_lowercase)
            {
                run(i + 1, u8::is_ascii_lowercase)
            } else if upper_end > start {
                upper_end
            } else if s[i].is_ascii_digit() {
                run(i, u8::is_ascii_digit)
            } else {
                i += 1;
                continue;
            };
            return Some(&s[start..i]);
        }
        None
    })
}

/// Chunk content plus the file stem twice and the last three directory names,
/// as `pathlib.Path` splits a repo-relative `/` path.
pub fn enrich_for_bm25(content: &str, file_path: &str) -> String {
    let parts: Vec<&str> = file_path
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    let (name, dirs) = parts.split_last().map_or(("", &[][..]), |(n, d)| (*n, d));
    let dir_text = dirs[dirs.len().saturating_sub(3)..].join(" ");
    let stem = stem(name);
    format!("{content} {stem} {stem} {dir_text}")
}

/// `PurePath.stem`: drop the last suffix unless the name is only a dot-prefix.
pub(crate) fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i < name.len() - 1 => &name[..i],
        _ => name,
    }
}

/// One BM25 term contribution, exactly as Semble's `get_scores` inner loop.
pub fn term_score(
    query_tf: usize,
    tf: u32,
    doc_len: u32,
    avgdl: f64,
    df: usize,
    n_docs: usize,
) -> f64 {
    let idf = (1.0 + (n_docs as f64 - df as f64 + 0.5) / (df as f64 + 0.5)).ln();
    let tf = f64::from(tf);
    let tfc = tf / (K1 * (1.0 - B + B * f64::from(doc_len) / avgdl) + tf);
    query_tf as f64 * idf * tfc
}

/// In-memory BM25 over tokenized documents, scores aligned with insertion order.
#[derive(Default)]
pub struct Bm25 {
    doc_lens: Vec<u32>,
    postings: HashMap<String, Vec<(usize, u32)>>,
}

impl Bm25 {
    pub fn add(&mut self, tokens: &[String]) {
        let doc = self.doc_lens.len();
        self.doc_lens.push(tokens.len() as u32);
        let mut counts: HashMap<&str, u32> = HashMap::new();
        for t in tokens {
            *counts.entry(t).or_default() += 1;
        }
        for (term, tf) in counts {
            self.postings
                .entry(term.to_owned())
                .or_default()
                .push((doc, tf));
        }
    }

    /// Add a document already reduced to its length and term frequencies.
    pub fn push(&mut self, doc_len: u32, terms: &[(String, u32)]) {
        let doc = self.doc_lens.len();
        self.doc_lens.push(doc_len);
        for (term, tf) in terms {
            self.postings
                .entry(term.clone())
                .or_default()
                .push((doc, *tf));
        }
    }

    pub fn scores(&self, query: &[String]) -> Vec<f64> {
        let mut scores = vec![0.0; self.doc_lens.len()];
        let corpus = crate::search::Corpus {
            docs: self.doc_lens.len(),
            total_len: self.total_len(),
        };
        let postings = |term: &str| -> Vec<Posting> {
            self.postings(term)
                .iter()
                .map(|&(doc, tf)| (doc as i64, tf, self.doc_lens[doc]))
                .collect()
        };
        for (doc, score) in corpus_scores(query, corpus, &postings) {
            scores[doc as usize] = score;
        }
        scores
    }

    /// The documents holding `term`, with its frequency in each.
    pub fn postings(&self, term: &str) -> &[(usize, u32)] {
        self.postings.get(term).map_or(&[], Vec::as_slice)
    }

    pub fn doc_len(&self, doc: usize) -> u32 {
        self.doc_lens[doc]
    }

    pub fn total_len(&self) -> u64 {
        self.doc_lens.iter().map(|&l| u64::from(l)).sum()
    }
}

/// One document holding a term: `(doc id, tf, doc length)`.
pub type Posting = (i64, u32, u32);

/// BM25 of `query` over a corpus read on demand: `postings(term)` gives
/// `(doc, tf, doc length)` for the documents holding `term`. Returns every
/// document that scored, with its score. Each document's score sums its terms
/// in query order, as [`Bm25::scores`] does.
pub fn corpus_scores(
    query: &[String],
    corpus: crate::search::Corpus,
    postings: &dyn Fn(&str) -> Vec<Posting>,
) -> Vec<(i64, f64)> {
    let n = corpus.docs;
    if query.is_empty() || n == 0 {
        return Vec::new();
    }
    let avgdl = corpus.total_len as f64 / n as f64;
    let mut query_tf: Vec<(&str, usize)> = Vec::new();
    for t in query {
        match query_tf.iter_mut().find(|(q, _)| q == t) {
            Some((_, c)) => *c += 1,
            None => query_tf.push((t, 1)),
        }
    }
    let mut order: Vec<i64> = Vec::new();
    let mut scores: HashMap<i64, f64> = HashMap::new();
    for (term, qtf) in query_tf {
        let docs = postings(term);
        let df = docs.len();
        for (doc, tf, len) in docs {
            let entry = scores.entry(doc).or_insert_with(|| {
                order.push(doc);
                0.0
            });
            *entry += term_score(qtf, tf, len, avgdl, df, n);
        }
    }
    order.into_iter().map(|d| (d, scores[&d])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docstring_examples() {
        assert_eq!(
            split_identifier("HandlerStack"),
            ["handlerstack", "handler", "stack"]
        );
        assert_eq!(split_identifier("my_func"), ["my_func", "my", "func"]);
        assert_eq!(split_identifier("simple"), ["simple"]);
        assert_eq!(
            split_identifier("getHTTPResponse"),
            ["gethttpresponse", "get", "http", "response"]
        );
        assert_eq!(
            split_identifier("XMLParser"),
            ["xmlparser", "xml", "parser"]
        );
    }

    #[test]
    fn stems_like_pathlib() {
        assert_eq!(stem("a.d.ts"), "a.d");
        assert_eq!(stem(".gitignore"), ".gitignore");
        assert_eq!(stem("Makefile"), "Makefile");
        assert_eq!(stem("x."), "x.");
    }
}
