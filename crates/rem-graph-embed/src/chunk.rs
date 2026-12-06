//! Semble's chunker (`semble/chunking/{core,chunking}.py`), ported verbatim:
//! split a tree-sitter tree into sibling groups of at most 750 bytes, recurse
//! into oversized nodes, then merge adjacent groups; files with no tree are
//! chunked by line (lengths in chars, as Python's `str`). The caller parses —
//! grammars belong to `rem-graph-extract`. Parity: `tests/semble_chunk_parity.rs`.

use tree_sitter::Node;

pub const DESIRED_CHUNK_LEN: usize = 750;
const MIN_CHUNK_SIZE: usize = 50;
const RECURSION_DEPTH: usize = 500;

/// A chunk as byte offsets into the source, with 1-based inclusive lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkSpan {
    pub start: usize,
    pub end: usize,
    pub start_line: usize,
    pub end_line: usize,
}

/// `[start, end)` in bytes; `len` is in the unit the merge compares (bytes for
/// tree groups, chars for lines).
#[derive(Clone, Copy)]
struct Group {
    start: usize,
    end: usize,
    len: usize,
}

/// `chunk_source`: tree chunks when `root` is given, else line chunks.
pub fn chunk_source(source: &str, root: Option<Node<'_>>) -> Vec<ChunkSpan> {
    if source.chars().all(is_py_space) {
        return Vec::new();
    }
    let groups = match root {
        Some(root) => merge_adjacent(&merge_node(root, 0)),
        None => merge_adjacent(&line_groups(source)),
    };
    // Byte offsets of every '\n', so each line number is a binary search
    // instead of a rescan from the start of the file.
    let newlines: Vec<usize> = source
        .bytes()
        .enumerate()
        .filter_map(|(i, b)| (b == b'\n').then_some(i))
        .collect();
    groups
        .iter()
        .map(|g| span(source, &newlines, g.start, g.end))
        .collect()
}

/// Python's `str.isspace`, which also counts the \x1c..\x1f separators.
fn is_py_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

fn merge_node(node: Node<'_>, depth: usize) -> Vec<Group> {
    let whole = |n: Node<'_>| Group {
        start: n.start_byte(),
        end: n.end_byte(),
        len: n.end_byte() - n.start_byte(),
    };
    if node.child_count() == 0 || depth > RECURSION_DEPTH || whole(node).len < MIN_CHUNK_SIZE {
        return vec![whole(node)];
    }
    let children: Vec<Node<'_>> = node.children(&mut node.walk()).collect();
    let mut groups = Vec::new();
    let mut i = 0;
    while i < children.len() {
        let mut g = whole(children[i]);
        i += 1;
        if g.len > DESIRED_CHUNK_LEN {
            groups.extend(merge_node(children[i - 1], depth + 1));
            continue;
        }
        while let Some(&c) = children.get(i) {
            let c = whole(c);
            if g.len + c.len > DESIRED_CHUNK_LEN {
                break;
            }
            g.end = c.end;
            g.len += c.len;
            i += 1;
        }
        // Semble's ChunkBoundary keeps only start/end: the merge that follows
        // measures this group as its span, gaps between children included.
        groups.push(Group {
            len: g.end - g.start,
            ..g
        });
    }
    groups
}

fn merge_adjacent(groups: &[Group]) -> Vec<Group> {
    let Some((&first, rest)) = groups.split_first() else {
        return Vec::new();
    };
    let mut merged = Vec::new();
    let mut cur = first;
    for &g in rest {
        if cur.len + g.len > DESIRED_CHUNK_LEN {
            merged.push(cur);
            cur = g;
        } else {
            cur.end = g.end;
            cur.len += g.len;
        }
    }
    merged.push(cur);
    merged
}

/// `str.splitlines(keepends=True)` as groups.
fn line_groups(source: &str) -> Vec<Group> {
    let mut groups = Vec::new();
    let (mut start, mut chars) = (0, 0);
    let mut it = source.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        chars += 1;
        let mut end = i + c.len_utf8();
        let is_break = matches!(
            c,
            '\n' | '\r'
                | '\x0b'
                | '\x0c'
                | '\x1c'
                | '\x1d'
                | '\x1e'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if c == '\r' && it.peek().is_some_and(|&(_, n)| n == '\n') {
            it.next();
            chars += 1;
            end += 1;
        }
        if is_break {
            groups.push(Group {
                start,
                end,
                len: chars,
            });
            (start, chars) = (end, 0);
        }
    }
    if start < source.len() {
        groups.push(Group {
            start,
            end: source.len(),
            len: chars,
        });
    }
    groups
}

/// Semble keeps at least one char (`max(end - 1, start)`) and counts lines up
/// to the chunk's last char.
fn span(source: &str, newlines: &[usize], start: usize, end: usize) -> ChunkSpan {
    let end = if end > start {
        end
    } else {
        source[start..]
            .chars()
            .next()
            .map_or(start, |c| start + c.len_utf8())
    };
    let last_char = source[..end]
        .char_indices()
        .next_back()
        .map_or(start, |(i, _)| i.max(start));
    let lines_before = |at: usize| newlines.partition_point(|&p| p < at);
    ChunkSpan {
        start,
        end,
        start_line: lines_before(start) + 1,
        end_line: lines_before(last_char) + 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_source_has_no_chunks() {
        assert!(chunk_source(" \n\t\x1c", None).is_empty());
    }

    #[test]
    fn lines_merge_up_to_desired_length_in_chars() {
        let line = format!("{}\n", "é".repeat(399)); // 400 chars, 799 bytes
        let src = line.repeat(3);
        let spans = chunk_source(&src, None);
        assert_eq!(spans.len(), 3, "each 400-char line is its own chunk");
        assert_eq!((spans[1].start_line, spans[1].end_line), (2, 2));
        let small = "ab\r\ncd\u{2028}ef";
        assert_eq!(chunk_source(small, None).len(), 1);
    }

    /// Line numbers come from one newline index, not a rescan per chunk: a
    /// 4 MB file used to take ~5.6 s (quadratic), now a few ms.
    #[test]
    fn large_file_chunks_in_linear_time() {
        let src = format!("{}\n", "x".repeat(79)).repeat(50_000); // 4 MB
        let t = std::time::Instant::now();
        let spans = chunk_source(&src, None);
        assert_eq!(spans.last().unwrap().end_line, 50_000);
        assert!(t.elapsed().as_secs() < 2, "took {:?}", t.elapsed());
    }
}
