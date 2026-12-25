//! Hugging Face `tokenizers` BertNormalizer + BertPreTokenizer + WordPiece, as
//! configured in potion-code-16M-v2's and blink-code-16M's `tokenizer.json`, with
//! `add_special_tokens=False`. Parity with the Python package is pinned by
//! `tests/model2vec_parity.rs`.
//!
//! ponytail: Unicode category tables come from the generating Python's
//! `unicodedata`; HF uses its own (older) tables, so a character whose category
//! changed between those versions can tokenize differently. Code text never hit
//! it in the parity corpus; regenerate the tables if a mismatch shows up.

use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

use crate::unicode_tables::{MARK_NONSPACING, OTHER, PUNCTUATION};

/// potion's `[PAD]` matches normalized text as a single word.
const PAD_NORMALIZED: &str = "[pad]";

fn in_table(table: &[(u32, u32)], c: char) -> bool {
    let c = c as u32;
    table
        .binary_search_by(|&(lo, hi)| {
            if hi < c {
                std::cmp::Ordering::Less
            } else if lo > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

fn is_whitespace(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r') || c.is_whitespace()
}

fn is_control(c: char) -> bool {
    !matches!(c, '\t' | '\n' | '\r') && in_table(OTHER, c)
}

fn is_chinese_char(c: char) -> bool {
    matches!(c as u32,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x20000..=0x2A6DF | 0x2A700..=0x2B73F
        | 0x2B740..=0x2B81F | 0x2B920..=0x2CEAF | 0xF900..=0xFAFF | 0x2F800..=0x2FA1F)
}

fn is_punctuation(c: char) -> bool {
    c.is_ascii_punctuation() || in_table(PUNCTUATION, c)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// BertNormalizer with clean_text, handle_chinese_chars, strip_accents and
/// lowercase all on, applied in that order.
fn normalize(text: &str) -> String {
    let mut cleaned = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\0' || c == '\u{fffd}' || is_control(c) {
            continue;
        }
        if is_whitespace(c) {
            cleaned.push(' ');
        } else if is_chinese_char(c) {
            cleaned.push(' ');
            cleaned.push(c);
            cleaned.push(' ');
        } else {
            cleaned.push(c);
        }
    }
    // Char-wise lowercase (no final-sigma rule), as HF does.
    cleaned
        .nfd()
        .filter(|&c| !in_table(MARK_NONSPACING, c))
        .flat_map(char::to_lowercase)
        .collect()
}

pub(crate) struct WordPiece<'a> {
    pub vocab: &'a HashMap<String, u32>,
    pub unk_id: u32,
    /// Added tokens matched in the raw text.
    pub specials: &'a [(&'static str, u32)],
    pub pad_id: Option<u32>,
    pub max_input_chars_per_word: usize,
}

impl WordPiece<'_> {
    /// Token ids for `text`, including `[UNK]` ids (model2vec drops them).
    pub fn encode(&self, text: &str) -> Vec<u32> {
        let mut ids = Vec::new();
        let mut start = 0;
        for (i, _) in text.match_indices('[') {
            if let Some(&(literal, id)) = self
                .specials
                .iter()
                .find(|(literal, _)| text[i..].starts_with(literal))
            {
                self.encode_normalized(&normalize(&text[start..i]), &mut ids);
                ids.push(id);
                start = i + literal.len();
            }
        }
        self.encode_normalized(&normalize(&text[start..]), &mut ids);
        ids
    }

    fn encode_normalized(&self, norm: &str, ids: &mut Vec<u32>) {
        let mut rest = norm;
        if let Some(pad_id) = self.pad_id {
            let mut from = 0;
            while let Some(off) = rest[from..].find(PAD_NORMALIZED) {
                let (s, e) = (from + off, from + off + PAD_NORMALIZED.len());
                let before_ok = !rest[..s].chars().next_back().is_some_and(is_word_char);
                let after_ok = !rest[e..].chars().next().is_some_and(is_word_char);
                if before_ok && after_ok {
                    self.pre_tokenize(&rest[..s], ids);
                    ids.push(pad_id);
                    rest = &rest[e..];
                    from = 0;
                } else {
                    from = s + 1;
                }
            }
        }
        self.pre_tokenize(rest, ids);
    }

    /// BertPreTokenizer: split on whitespace, isolate each punctuation char.
    fn pre_tokenize(&self, text: &str, ids: &mut Vec<u32>) {
        for chunk in text.split(is_whitespace) {
            let mut start = 0;
            for (i, c) in chunk.char_indices() {
                if is_punctuation(c) {
                    self.word(&chunk[start..i], ids);
                    self.word(&chunk[i..i + c.len_utf8()], ids);
                    start = i + c.len_utf8();
                }
            }
            self.word(&chunk[start..], ids);
        }
    }

    /// Greedy longest-match-first WordPiece; any unmatched position makes the
    /// whole word `[UNK]`.
    fn word(&self, word: &str, ids: &mut Vec<u32>) {
        if word.is_empty() {
            return;
        }
        if word.chars().count() > self.max_input_chars_per_word {
            ids.push(self.unk_id);
            return;
        }
        let mark = ids.len();
        let mut start = 0;
        let mut piece = String::new();
        while start < word.len() {
            let mut end = word.len();
            let found = loop {
                piece.clear();
                if start > 0 {
                    piece.push_str("##");
                }
                piece.push_str(&word[start..end]);
                if let Some(&id) = self.vocab.get(&piece) {
                    break Some(id);
                }
                match word[start..end].char_indices().next_back() {
                    Some((last, _)) if last > 0 => end = start + last,
                    _ => break None,
                }
            };
            match found {
                Some(id) => {
                    ids.push(id);
                    start = end;
                }
                None => {
                    ids.truncate(mark);
                    ids.push(self.unk_id);
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_cleans_strips_and_pads() {
        assert_eq!(normalize("Café\tX\u{0}\u{200b}中"), "cafe x 中 ");
        assert_eq!(normalize("İ"), "i");
    }

    #[test]
    fn tables_are_sorted_and_disjoint() {
        for t in [MARK_NONSPACING, OTHER, PUNCTUATION] {
            assert!(t.windows(2).all(|w| w[0].1 < w[1].0) && t.iter().all(|r| r.0 <= r.1));
        }
    }
}
