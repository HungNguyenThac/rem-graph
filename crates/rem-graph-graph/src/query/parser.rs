use rem_graph_core::types::{Language, NodeKind};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedQuery {
    pub text: String,
    pub kinds: Vec<NodeKind>,
    pub languages: Vec<Language>,
    pub path_filters: Vec<String>,
    pub name_filters: Vec<String>,
}

fn node_kind_from_str(value: &str) -> Option<NodeKind> {
    NodeKind::ALL
        .into_iter()
        .find(|kind| kind.as_str() == value)
}

fn language_from_str(value: &str) -> Option<Language> {
    Language::ALL
        .into_iter()
        .find(|language| language.as_str() == value)
}

fn unquote(s: &str) -> &str {
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"' {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

fn tokenize(raw: &str) -> Vec<String> {
    let chars: Vec<char> = raw.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() {
            if chars[i] == '"' {
                match chars[i + 1..].iter().position(|&c| c == '"') {
                    Some(rel) => {
                        i = i + 1 + rel + 1;
                        continue;
                    }
                    None => {
                        i = chars.len();
                        break;
                    }
                }
            }
            i += 1;
        }
        tokens.push(chars[start..i].iter().collect());
    }
    tokens
}

pub fn parse_query(raw: &str) -> ParsedQuery {
    let mut out = ParsedQuery::default();
    let tokens = tokenize(raw);
    let mut text_parts: Vec<String> = Vec::new();

    for tok in &tokens {
        let colon = tok.find(':');
        let colon = match colon {
            Some(idx) if idx > 0 && idx != tok.len() - 1 => idx,
            _ => {
                text_parts.push(tok.clone());
                continue;
            }
        };
        let key = tok[..colon].to_lowercase();
        let value_raw = unquote(&tok[colon + 1..]).to_string();
        if value_raw.is_empty() {
            text_parts.push(tok.clone());
            continue;
        }
        match key.as_str() {
            "kind" => match node_kind_from_str(&value_raw) {
                Some(kind) => out.kinds.push(kind),
                None => text_parts.push(tok.clone()),
            },
            "lang" | "language" => {
                let lower = value_raw.to_lowercase();
                match language_from_str(&lower) {
                    Some(language) => out.languages.push(language),
                    None => text_parts.push(tok.clone()),
                }
            }
            "path" => out.path_filters.push(value_raw),
            "name" => out.name_filters.push(value_raw),
            _ => text_parts.push(tok.clone()),
        }
    }

    out.text = text_parts.join(" ").trim().to_string();
    out
}

/// Ukkonen banded Levenshtein edit distance on ASCII byte slices where `b_lower`
/// is already ASCII-lowercased and `a` is folded on the fly. Reuses `prev` and
/// `cur` scratch buffers for zero per-candidate heap allocation.
///
/// Time: `O((2 * max_dist + 1) * min(a.len(), b_lower.len()))`; Space: `O(b_lower.len())` reused.
pub fn bounded_edit_distance_ascii_ignore_case(
    a: &[u8],
    b_lower: &[u8],
    max_dist: usize,
    prev: &mut Vec<usize>,
    cur: &mut Vec<usize>,
) -> usize {
    let al = a.len();
    let bl = b_lower.len();
    let max_dist = max_dist.min(al.max(bl));
    let inf = max_dist.saturating_add(1);
    if al.abs_diff(bl) > max_dist {
        return inf;
    }
    if al == 0 {
        return bl;
    }
    if bl == 0 {
        return al;
    }
    if max_dist == 0 {
        return if a
            .iter()
            .zip(b_lower.iter())
            .all(|(x, y)| x.to_ascii_lowercase() == *y)
        {
            0
        } else {
            1
        };
    }

    let needed = bl + 1;
    if prev.len() < needed {
        prev.resize(needed, 0);
    }
    if cur.len() < needed {
        cur.resize(needed, 0);
    }

    let init_end = max_dist.min(bl);
    for (j, cell) in prev.iter_mut().enumerate().take(init_end + 1) {
        *cell = j;
    }
    if init_end < bl {
        prev[init_end + 1] = inf;
    }

    for (idx, &a_byte) in a.iter().enumerate() {
        let i = idx + 1;
        let a_low = a_byte.to_ascii_lowercase();
        let j_start = i.saturating_sub(max_dist).max(1);
        let j_end = (i + max_dist).min(bl);

        cur[j_start - 1] = if j_start == 1 { i } else { inf };
        let mut row_min = inf;
        for j in j_start..=j_end {
            let cost = usize::from(a_low != b_lower[j - 1]);
            let insertion = cur[j - 1] + 1;
            let deletion = prev[j] + 1;
            let substitution = prev[j - 1] + cost;
            let v = insertion.min(deletion).min(substitution);
            cur[j] = v;
            if v < row_min {
                row_min = v;
            }
        }
        if row_min > max_dist {
            return inf;
        }
        if j_end < bl {
            cur[j_end + 1] = inf;
        }
        std::mem::swap(prev, cur);
    }
    prev[bl].min(inf)
}

/// Ukkonen banded Levenshtein edit distance on Unicode `char` slices reusing
/// caller-owned `prev` and `cur` scratch buffers.
///
/// Time: `O((2 * max_dist + 1) * min(a.len(), b.len()))`; Space: `O(b.len())` reused.
pub fn bounded_edit_distance_with_buf(
    a: &[char],
    b: &[char],
    max_dist: usize,
    prev: &mut Vec<usize>,
    cur: &mut Vec<usize>,
) -> usize {
    let al = a.len();
    let bl = b.len();
    let max_dist = max_dist.min(al.max(bl));
    let inf = max_dist.saturating_add(1);
    if al.abs_diff(bl) > max_dist {
        return inf;
    }
    if al == 0 {
        return bl;
    }
    if bl == 0 {
        return al;
    }
    if max_dist == 0 {
        return if a == b { 0 } else { 1 };
    }

    let needed = bl + 1;
    if prev.len() < needed {
        prev.resize(needed, 0);
    }
    if cur.len() < needed {
        cur.resize(needed, 0);
    }

    let init_end = max_dist.min(bl);
    for (j, cell) in prev.iter_mut().enumerate().take(init_end + 1) {
        *cell = j;
    }
    if init_end < bl {
        prev[init_end + 1] = inf;
    }

    for (idx, &a_ch) in a.iter().enumerate() {
        let i = idx + 1;
        let j_start = i.saturating_sub(max_dist).max(1);
        let j_end = (i + max_dist).min(bl);

        cur[j_start - 1] = if j_start == 1 { i } else { inf };
        let mut row_min = inf;
        for j in j_start..=j_end {
            let cost = usize::from(a_ch != b[j - 1]);
            let insertion = cur[j - 1] + 1;
            let deletion = prev[j] + 1;
            let substitution = prev[j - 1] + cost;
            let v = insertion.min(deletion).min(substitution);
            cur[j] = v;
            if v < row_min {
                row_min = v;
            }
        }
        if row_min > max_dist {
            return inf;
        }
        if j_end < bl {
            cur[j_end + 1] = inf;
        }
        std::mem::swap(prev, cur);
    }
    prev[bl].min(inf)
}

pub fn bounded_edit_distance(a: &str, b: &str, max_dist: usize) -> usize {
    if a == b {
        return 0;
    }
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let mut prev = Vec::new();
    let mut cur = Vec::new();
    bounded_edit_distance_with_buf(&a_chars, &b_chars, max_dist, &mut prev, &mut cur)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_edit_distance(a: &str, b: &str) -> usize {
        let a: Vec<char> = a.chars().collect();
        let b: Vec<char> = b.chars().collect();
        let mut prev: Vec<usize> = (0..=b.len()).collect();
        let mut cur = vec![0; b.len() + 1];
        for i in 1..=a.len() {
            cur[0] = i;
            for j in 1..=b.len() {
                let cost = usize::from(a[i - 1] != b[j - 1]);
                cur[j] = (cur[j - 1] + 1).min(prev[j] + 1).min(prev[j - 1] + cost);
            }
            std::mem::swap(&mut prev, &mut cur);
        }
        prev[b.len()]
    }

    #[test]
    fn banded_dp_matches_reference_across_ascii_utf8_and_buffer_reuse() {
        let cases = [
            ("", ""),
            ("", "a"),
            ("a", ""),
            ("abc", "abc"),
            ("abc", "ab"),
            ("abc", "axc"),
            ("kitten", "sitting"),
            ("sender", "Sender"),
            ("handle_search", "handle_serch"),
            ("handle_search", "hndle_serch"),
            ("handle_search", "totally_different"),
            ("café", "cafe"),
            ("đăng_nhập", "dang_nhap"),
            ("İb", "i\u{0307}b"),
            ("αβγδ", "αβδγ"),
        ];
        let mut prev = Vec::new();
        let mut cur = Vec::new();
        let mut cand_buf = Vec::new();
        for max_dist in [0, 1, 2] {
            for (a, b) in cases {
                let expected = reference_edit_distance(a, b).min(max_dist + 1);
                assert_eq!(
                    bounded_edit_distance(a, b, max_dist),
                    expected,
                    "bounded_edit_distance({a:?}, {b:?}, {max_dist})"
                );

                let a_low = a.to_lowercase();
                let b_low = b.to_lowercase();
                let expected_ic = reference_edit_distance(&a_low, &b_low).min(max_dist + 1);
                if a.is_ascii() && b_low.is_ascii() {
                    let got = bounded_edit_distance_ascii_ignore_case(
                        a.as_bytes(),
                        b_low.as_bytes(),
                        max_dist,
                        &mut prev,
                        &mut cur,
                    );
                    assert_eq!(
                        got, expected_ic,
                        "ascii_ignore_case({a:?}, {b_low:?}, {max_dist})"
                    );
                }
                cand_buf.clear();
                cand_buf.extend(a_low.chars());
                let b_chars: Vec<char> = b_low.chars().collect();
                let got_buf = bounded_edit_distance_with_buf(
                    &cand_buf, &b_chars, max_dist, &mut prev, &mut cur,
                );
                assert_eq!(
                    got_buf, expected_ic,
                    "with_buf({a_low:?}, {b_low:?}, {max_dist})"
                );
            }
        }
        // Public API must never overflow when callers pass `usize::MAX`.
        assert_eq!(bounded_edit_distance("kitten", "sitting", usize::MAX), 3);
        assert_eq!(
            bounded_edit_distance_ascii_ignore_case(
                b"Kitten",
                b"sitting",
                usize::MAX,
                &mut prev,
                &mut cur,
            ),
            3
        );
    }
}
