//! Markdown path detection and deterministic heading-outline extraction.
//!
//! Parses Markdown block structure with `tree-sitter-md`'s block grammar
//! (`LANGUAGE`) without registering Markdown as an indexed graph `Language`.

use std::borrow::Cow;
use std::path::Path;
use tree_sitter::{Node, Parser};

/// A single top-level document heading and its inclusive 1-based line span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdSection {
    /// Heading level (`1..=6`).
    pub level: u8,
    /// Trimmed heading text with optional ATX closing `#` markers removed.
    pub text: String,
    /// 1-based line where the heading begins.
    pub heading_line: usize,
    /// 1-based last non-blank line belonging to this section (ends before the
    /// next heading of the same or higher level, or at the last non-blank line
    /// of the document).
    pub end_line: usize,
}

/// Returns `true` when `path` has a Markdown extension (`.md`, `.mdx`, or
/// `.markdown`, ASCII case-insensitive).
#[must_use]
pub fn is_markdown_path(path: &str) -> bool {
    let file_name = path.rsplit(['/', '\\']).next().unwrap_or("");
    Path::new(file_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ext.eq_ignore_ascii_case("md")
                || ext.eq_ignore_ascii_case("mdx")
                || ext.eq_ignore_ascii_case("markdown")
        })
}

/// Extracts a deterministic heading outline from Markdown `source`.
///
/// Only document-level headings (ATX `1..=6` and setext `1..=2`) are returned;
/// YAML/TOML front matter, fenced/indented code blocks, HTML blocks, and
/// headings nested inside blockquotes or lists are ignored.
#[must_use]
pub fn outline(source: &str) -> Vec<MdSection> {
    let source = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    if source.is_empty() {
        return Vec::new();
    }

    // `tree-sitter-md`'s external scanner requires a terminating newline to
    // recognize final-line constructs such as setext underlines at EOF.
    // Appending a single `\n` when absent does not change logical line indices.
    let parsed_source: Cow<'_, str> = if source.ends_with('\n') {
        Cow::Borrowed(source)
    } else {
        let mut owned = String::with_capacity(source.len() + 1);
        owned.push_str(source);
        owned.push('\n');
        Cow::Owned(owned)
    };

    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_md::LANGUAGE.into())
        .is_err()
    {
        return Vec::new();
    }
    let Some(tree) = parser.parse(parsed_source.as_ref(), None) else {
        return Vec::new();
    };

    let mut headings = Vec::new();
    collect_document_headings(tree.root_node(), parsed_source.as_bytes(), &mut headings);
    if headings.is_empty() {
        return Vec::new();
    }

    let lines: Vec<&str> = parsed_source.lines().collect();
    let total_lines = lines.len();

    headings
        .iter()
        .enumerate()
        .map(|(index, heading)| {
            let next_boundary = headings[index + 1..]
                .iter()
                .find(|candidate| candidate.level <= heading.level)
                .map(|candidate| candidate.heading_line.saturating_sub(1))
                .unwrap_or(total_lines);

            let mut end_line = next_boundary.min(total_lines).max(heading.heading_end_line);
            while end_line > heading.heading_end_line
                && lines
                    .get(end_line - 1)
                    .is_some_and(|line| line.trim().is_empty())
            {
                end_line -= 1;
            }

            MdSection {
                level: heading.level,
                text: heading.text.clone(),
                heading_line: heading.heading_line,
                end_line,
            }
        })
        .collect()
}

/// Heading lookup over one document's outline: case folds every heading once so
/// a batch of queries does not repeat that work.
pub struct HeadingIndex<'a> {
    sections: &'a [MdSection],
    folded: Vec<String>,
}

impl<'a> HeadingIndex<'a> {
    #[must_use]
    pub fn new(sections: &'a [MdSection]) -> Self {
        let folded = sections.iter().map(|s| s.text.to_lowercase()).collect();
        Self { sections, folded }
    }

    /// Indices, in document order, of the headings `query` names. The first
    /// rule with any hit decides, so several indices mean the query is
    /// ambiguous and the caller must not pick one:
    ///
    /// 1. exact text (outer blanks and an ATX closing `#` run ignored);
    /// 2. case-insensitive text;
    /// 3. section number (`4.1` names `4.1 Title`, not `4.10` or `4.1.1`);
    /// 4. case-insensitive prefix of at least three characters; a trailing `…`
    ///    is dropped, so a heading cut short in an outline still resolves.
    ///
    /// When all four miss, a leading ATX marker (`## `, as outline lines print
    /// it) is dropped and the rules run once more.
    #[must_use]
    pub fn find(&self, query: &str) -> Vec<usize> {
        let hits = self.find_text(query);
        if !hits.is_empty() {
            return hits;
        }
        let marked = query.trim_start();
        let bare = marked.trim_start_matches('#');
        if bare.len() < marked.len() && bare.starts_with(char::is_whitespace) {
            return self.find_text(bare);
        }
        hits
    }

    fn find_text(&self, query: &str) -> Vec<usize> {
        let query = clean_atx_heading_text(query);
        if query.is_empty() {
            return Vec::new();
        }
        let folded = query.to_lowercase();
        let mut hits = self.positions(|i| self.sections[i].text == query);
        if hits.is_empty() {
            hits = self.positions(|i| self.folded[i] == folded);
        }
        if hits.is_empty() && is_section_number(&query) {
            hits = self.positions(|i| has_section_number(&self.sections[i].text, &query));
        }
        let prefix = folded.trim_end_matches('…').trim_end();
        if hits.is_empty() && prefix.chars().nth(2).is_some() && !is_section_number(prefix) {
            hits = self.positions(|i| self.folded[i].starts_with(prefix));
        }
        hits
    }

    fn positions(&self, matches: impl Fn(usize) -> bool) -> Vec<usize> {
        (0..self.sections.len()).filter(|&i| matches(i)).collect()
    }
}

/// `^\d+(\.\d+)*$`.
fn is_section_number(query: &str) -> bool {
    query
        .split('.')
        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

fn has_section_number(heading: &str, number: &str) -> bool {
    let Some(rest) = heading.strip_prefix(number) else {
        return false;
    };
    let mut rest = rest.chars();
    match rest.next() {
        None | Some(')') => true,
        // `4.` ends the number; `4.1` is a different, deeper one.
        Some('.') => !rest.next().is_some_and(|c| c.is_ascii_digit()),
        Some(c) => c.is_whitespace(),
    }
}

struct RawHeading {
    level: u8,
    text: String,
    heading_line: usize,
    heading_end_line: usize,
}

fn collect_document_headings(root: Node<'_>, source: &[u8], out: &mut Vec<RawHeading>) {
    // Walk `document` and nested `section` nodes only (never descending into
    // `block_quote`, `list`, code blocks, or HTML blocks) using an explicit
    // stack in document order.
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "document" | "section" => {
                let start = stack.len();
                let mut cursor = node.walk();
                stack.extend(node.children(&mut cursor));
                stack[start..].reverse();
            }
            "atx_heading" => {
                if let Some(heading) = parse_atx_heading(node, source) {
                    out.push(heading);
                }
            }
            "setext_heading" => {
                if let Some(heading) = parse_setext_heading(node, source) {
                    out.push(heading);
                }
            }
            _ => {}
        }
    }
}

fn parse_atx_heading(node: Node<'_>, source: &[u8]) -> Option<RawHeading> {
    let mut cursor = node.walk();
    let level = node
        .children(&mut cursor)
        .find_map(|child| match child.kind() {
            "atx_h1_marker" => Some(1),
            "atx_h2_marker" => Some(2),
            "atx_h3_marker" => Some(3),
            "atx_h4_marker" => Some(4),
            "atx_h5_marker" => Some(5),
            "atx_h6_marker" => Some(6),
            _ => None,
        })?;

    let raw_text = node
        .child_by_field_name("heading_content")
        .and_then(|content| content.utf8_text(source).ok())
        .unwrap_or("");
    let text = clean_atx_heading_text(raw_text);
    let heading_line = node.start_position().row + 1;

    Some(RawHeading {
        level,
        text,
        heading_line,
        heading_end_line: heading_line,
    })
}

/// Trims surrounding whitespace and strips an optional CommonMark ATX closing
/// `#` sequence (one or more `#` preceded by ASCII space or tab, followed only
/// by optional spaces/tabs).
fn clean_atx_heading_text(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let without_trailing_hashes = trimmed.trim_end_matches('#');
    if without_trailing_hashes.len() < trimmed.len() {
        if without_trailing_hashes.is_empty() {
            return String::new();
        }
        if without_trailing_hashes.ends_with([' ', '\t']) {
            return without_trailing_hashes.trim_end().to_string();
        }
    }
    trimmed.to_string()
}

fn parse_setext_heading(node: Node<'_>, source: &[u8]) -> Option<RawHeading> {
    let mut cursor = node.walk();
    let (level, underline_line) =
        node.children(&mut cursor)
            .find_map(|child| match child.kind() {
                "setext_h1_underline" => Some((1, child.start_position().row + 1)),
                "setext_h2_underline" => Some((2, child.start_position().row + 1)),
                _ => None,
            })?;

    let raw_text = node
        .child_by_field_name("heading_content")
        .and_then(|content| content.utf8_text(source).ok())
        .unwrap_or("");
    let text = raw_text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");

    let heading_line = node.start_position().row + 1;
    let heading_end_line = underline_line.max(heading_line);

    Some(RawHeading {
        level,
        text,
        heading_line,
        heading_end_line,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_path_detection_handles_extensions_and_case() {
        for valid in [
            "README.md",
            "docs/guide.MD",
            "pages/home.mdx",
            "pages/Home.MdX",
            "notes.markdown",
            "NOTES.MARKDOWN",
            "a/b/c/file.md",
            "a\\b\\file.md",
        ] {
            assert!(is_markdown_path(valid), "expected markdown path: {valid}");
        }

        for invalid in [
            "",
            ".md",
            "dir/.md",
            "dir\\.md",
            "README",
            "README.md.bak",
            "notes.txt",
            "docs/guide.rst",
            "dir.md/",
            "dir.md\\",
            "src/main.rs",
        ] {
            assert!(
                !is_markdown_path(invalid),
                "expected non-markdown path: {invalid}"
            );
        }
    }

    fn sec(level: u8, text: &str, heading_line: usize, end_line: usize) -> MdSection {
        MdSection {
            level,
            text: text.to_string(),
            heading_line,
            end_line,
        }
    }

    #[test]
    fn markdown_outline_table_acceptance_cases() {
        struct Case {
            name: &'static str,
            input: &'static str,
            expected: Vec<MdSection>,
        }

        let cases = vec![
            Case {
                name: "atx levels 1 through 6 with closing hashes and nesting",
                input: "\
# Level 1 #
intro
## Level 2 ##
body 2
### Level 3 ###   
body 3
#### Level 4
body 4
##### Level 5 #####
body 5
###### Level 6 ######
body 6

## C# and Foo#bar

###   Spaced   ###
end
",
                expected: vec![
                    sec(1, "Level 1", 1, 17),
                    sec(2, "Level 2", 3, 12),
                    sec(3, "Level 3", 5, 12),
                    sec(4, "Level 4", 7, 12),
                    sec(5, "Level 5", 9, 12),
                    sec(6, "Level 6", 11, 12),
                    sec(2, "C# and Foo#bar", 14, 17),
                    sec(3, "Spaced", 16, 17),
                ],
            },
            Case {
                name: "atx leading indentation and non-headings",
                input: "\
   # Indented 3 spaces
#hashtag not heading
####### Seven hashes not heading
## Sibling
",
                expected: vec![sec(1, "Indented 3 spaces", 1, 4), sec(2, "Sibling", 4, 4)],
            },
            Case {
                name: "atx adjacent headings and trailing blank lines",
                input: "# First\n\n\n# Second\n# Third\nbody\n\n\n",
                expected: vec![
                    sec(1, "First", 1, 1),
                    sec(1, "Second", 4, 4),
                    sec(1, "Third", 5, 6),
                ],
            },
            Case {
                name: "higher level heading before lower level and skipped levels",
                input: "\
## Intro
intro line

# Main
#### Deep
deep line

## Mid
mid line
",
                expected: vec![
                    sec(2, "Intro", 1, 2),
                    sec(1, "Main", 4, 9),
                    sec(4, "Deep", 5, 6),
                    sec(2, "Mid", 8, 9),
                ],
            },
            Case {
                name: "setext h1 and h2 including multiline and no-body underline",
                input: "\
Main Title
==========

Intro.

Sub Title
---------
Body under sub.

Empty Setext
------------

Multi
Line
====
Final line.
",
                expected: vec![
                    sec(1, "Main Title", 1, 11),
                    sec(2, "Sub Title", 6, 8),
                    sec(2, "Empty Setext", 10, 11),
                    sec(1, "Multi Line", 13, 16),
                ],
            },
            Case {
                name: "thematic break is not a setext heading",
                input: "\
# Top

Paragraph.

---

After rule.
",
                expected: vec![sec(1, "Top", 1, 7)],
            },
            Case {
                name: "hashes in backtick and tilde fenced code blocks are ignored",
                input: "\
# Real Heading

```bash
# not a heading
## also not a heading
Setext Inside Fence
===================
```

~~~python
# tilde fence comment
### still not a heading
~~~

````markdown
```
# nested fence heading
```
````

## After Fences
done
",
                expected: vec![
                    sec(1, "Real Heading", 1, 22),
                    sec(2, "After Fences", 21, 22),
                ],
            },
            Case {
                name: "hashes in indented code blocks are ignored",
                input: "\
## Code Section

    # four spaces indented
    ## also indented

\t# tab indented

## Next Section
ok
",
                expected: vec![sec(2, "Code Section", 1, 6), sec(2, "Next Section", 8, 9)],
            },
            Case {
                name: "hashes in html blocks and comments are ignored",
                input: "\
# Html Section

<div>
# not heading in div
</div>

<!--
# not heading in comment
-->

<pre>
## not heading in pre
</pre>

## After Html
tail
",
                expected: vec![sec(1, "Html Section", 1, 16), sec(2, "After Html", 15, 16)],
            },
            Case {
                name: "yaml front matter at start of file is ignored",
                input: "\
---
title: Architecture
# comment inside yaml front matter
tags:
  - docs
---

# Real First Heading
body line

## Child
child line
",
                expected: vec![sec(1, "Real First Heading", 8, 12), sec(2, "Child", 11, 12)],
            },
            Case {
                name: "yaml front matter only yields empty outline",
                input: "\
---
title: Empty Doc
---

Just a paragraph.
",
                expected: vec![],
            },
            Case {
                name: "headings in blockquotes and lists are not document sections",
                input: "\
# Top

> # Quoted H1
>
> ## Quoted H2
>
> Quoted Setext
> =============

- # Bullet H1
* ## Star H2
+ ### Plus H3
1. # Ordered H1
2. item paragraph

   ## Indented Heading Inside List Item

## Real Second
after list
",
                expected: vec![sec(1, "Top", 1, 19), sec(2, "Real Second", 18, 19)],
            },
            Case {
                name: "crlf line endings across front matter, atx, setext, and fences",
                input: "---\r\ntitle: CRLF\r\n---\r\n\r\n# One ##\r\nbody\r\n\r\nTwo\r\n---\r\n```sh\r\n# ignore\r\n```\r\n\r\n",
                expected: vec![sec(1, "One", 5, 12), sec(2, "Two", 8, 12)],
            },
            Case {
                name: "utf8 bom before atx heading",
                input: "\u{FEFF}# With BOM\nbody\n",
                expected: vec![sec(1, "With BOM", 1, 2)],
            },
            Case {
                name: "utf8 bom before yaml front matter",
                input: "\u{FEFF}---\ntitle: BOM\n---\n# After Front Matter\n",
                expected: vec![sec(1, "After Front Matter", 4, 4)],
            },
            Case {
                name: "empty file",
                input: "",
                expected: vec![],
            },
            Case {
                name: "whitespace only and bom only",
                input: "\u{FEFF}   \n\t\n",
                expected: vec![],
            },
            Case {
                name: "no headings document",
                input: "Just text.\n\n- bullet\n- another\n\n```md\n# not real\n```\n",
                expected: vec![],
            },
            Case {
                name: "no trailing newline at eof for setext",
                input: "# First\n\nSecond\n------",
                expected: vec![sec(1, "First", 1, 4), sec(2, "Second", 3, 4)],
            },
            Case {
                name: "no trailing newline at eof for atx",
                input: "# First\n\n## Final ATX",
                expected: vec![sec(1, "First", 1, 3), sec(2, "Final ATX", 3, 3)],
            },
            Case {
                name: "atx closing hashes preceded by tab",
                input: "## Tabbed\t##\n###\tTab Before And After\t###\t\n",
                expected: vec![sec(2, "Tabbed", 1, 2), sec(3, "Tab Before And After", 2, 2)],
            },
            Case {
                name: "unclosed fenced code block at eof ignores inner hashes",
                input: "# Top\n\n```md\n# inside unclosed fence\n## still inside\n",
                expected: vec![sec(1, "Top", 1, 5)],
            },
            Case {
                name: "yaml front matter with blank line, comment, and setext right after",
                input: "\
---
title: Front

# comment after blank line in front matter
author: Team
---
Setext After Front Matter
=========================
Body line.
",
                expected: vec![sec(1, "Setext After Front Matter", 7, 9)],
            },
            Case {
                name: "yaml front matter with crlf and comment",
                input: "---\r\ntitle: A\r\n# comment\r\n---\r\n# Real\r\nbody\r\n",
                expected: vec![sec(1, "Real", 5, 6)],
            },
            Case {
                name: "atx escaped hash and non-space trailing hash",
                input: "## Foo \\#\n## Title###\n### Bare\n",
                expected: vec![
                    sec(2, "Foo \\#", 1, 1),
                    sec(2, "Title###", 2, 3),
                    sec(3, "Bare", 3, 3),
                ],
            },
            Case {
                name: "html script style details blocks without blank line",
                input: "\
# Top

<script>
# not heading in script
</script>

<style>
## not heading in style
</style>

<details>
### not heading in details
</details>

## Bottom
ok
",
                expected: vec![sec(1, "Top", 1, 16), sec(2, "Bottom", 15, 16)],
            },
            Case {
                name: "nested blockquote inside list and list inside blockquote",
                input: "\
# Doc

- item
  > # Nested quoted in list
> - ## Nested list in quote

## End
tail
",
                expected: vec![sec(1, "Doc", 1, 8), sec(2, "End", 7, 8)],
            },
            Case {
                name: "whitespace-only lines trimmed from section end",
                input: "# A\r\nbody\r\n   \r\n\t\r\n# B\r\nend\r\n   \r\n",
                expected: vec![sec(1, "A", 1, 2), sec(1, "B", 5, 6)],
            },
            Case {
                name: "empty atx headings and toml front matter",
                input: "+++\ntitle = \"Doc\"\n+++\n##\n### ###\n# Non-Empty\n",
                expected: vec![
                    sec(2, "", 4, 5),
                    sec(3, "", 5, 5),
                    sec(1, "Non-Empty", 6, 6),
                ],
            },
            Case {
                name: "vietnamese diacritics and inline syntax preserved in heading text",
                input: "\
# Tổng quan — Kiến trúc

## 4.10 Lệnh lưu theo widget (`rem_graph_node`)
Nội dung tiếng Việt.
",
                expected: vec![
                    sec(1, "Tổng quan — Kiến trúc", 1, 4),
                    sec(2, "4.10 Lệnh lưu theo widget (`rem_graph_node`)", 3, 4),
                ],
            },
        ];

        for case in cases {
            assert_eq!(
                outline(case.input),
                case.expected,
                "failed case: {}",
                case.name
            );
        }
    }

    const SYNTHETIC_INTEGRATION_DOC: &str = "\
---
title: Tài liệu tích hợp dịch vụ
# bình luận trong front matter không phải heading
version: 2
---

Tài liệu tích hợp tổng hợp
==========================

Mở đầu tổng quan hệ thống.

## 1. Mục tiêu và phạm vi ##
Mô tả phạm vi triển khai.

### 1.1 Đối tượng sử dụng
Đội frontend và backend.

### 1.2 Thuật ngữ chính
- Phiên làm việc
- Bản nháp

## 2. Xác thực và phân quyền
Luồng kiểm tra quyền truy cập.

### 2.1 Chuỗi tiêu đề HTTP
```http
# comment trong code fence không tính là heading
Authorization: Bearer token
```

### 2.2 Gia hạn phiên
Chi tiết gia hạn.

## 3. Mô hình dữ liệu
Cấu trúc bản ghi chính.

### 3.1 Thực thể bài học
Các trường bắt buộc.

### 3.2 Thực thể thành phần
Các trường mở rộng.

## 4. Danh mục API đồng bộ
Tổng hợp điểm cuối.

### 4.1 Tải danh sách gốc
Trả về trang đầu tiên.

### 4.2 Tải chi tiết theo mã
Trả về đầy đủ cấu trúc.

### 4.3 Tạo bản ghi mới
Kiểm tra hợp lệ đầu vào.

### 4.4 Cập nhật tiêu đề
Cập nhật cục bộ.

### 4.5 Sắp xếp thứ tự mục
Đổi chỉ số hiển thị.

### 4.6 Nhân bản nhánh nội dung
Sao chép sâu.

### 4.7 Xoá mềm bản ghi
Đánh dấu đã lưu trữ.

### 4.8 Khôi phục từ thùng rác
Bỏ đánh dấu lưu trữ.

### 4.9 Xuất gói dữ liệu
~~~bash
# lệnh kiểm tra trong tilde fence
curl -sS https://example.invalid/export
~~~

### 4.10 Lệnh lưu theo widget
Gửi phần thay đổi từng thành phần.

#### 4.10.1 Cấu trúc tải trọng
JSON chuẩn hoá.

#### 4.10.2 Phản hồi xung đột phiên bản
Mã 409 khi lệch phiên bản.

## 5. Luồng sự kiện thời gian thực
Kết nối đẩy cập nhật.

### 5.1 Tái kết nối tự động
> # Heading trong blockquote không tạo mục tài liệu
> Giãn cách theo hàm mũ.

### 5.2 Đồng bộ trạng thái ngoại tuyến
- # Heading trong danh sách không tạo mục tài liệu
- Ghi đệm cục bộ.

## 6. Kiểm thử và xác minh
Chiến lược kiểm thử.

### 6.1 Kiểm thử hợp đồng
So khớp schema.

### 6.2 Kiểm thử hiệu năng
Đo độ trễ p95.

## 7. Vận hành và giám sát
Chỉ số cần theo dõi.

### 7.1 Nhật ký có cấu trúc
Định dạng JSON.

## 8. Phụ lục triển khai
Tài liệu tham chiếu nhanh.

### 8.1 Biến môi trường
Danh sách biến bắt buộc.

### 8.2 Ma trận tương thích
Phiên bản hỗ trợ.

### 8.3 Quy trình khôi phục sự cố
Các bước hoàn tác.

### 8.4 Kiểm tra sau triển khai
Danh sách xác nhận.

### 8.5 Giới hạn tốc độ
Chính sách giới hạn.

### 8.6 Lịch trình chuyển đổi
Các mốc triển khai.

Ghi chú cuối tài liệu
---------------------

Tổng kết và liên hệ.
";

    #[test]
    fn markdown_heading_lookup_applies_rules_in_order_without_guessing() {
        let source = "# Guide\n## 4. Widgets\n### 4.1 Load\n#### 4.1.1 Cache\n\
                      ### 4.10 Lệnh lưu theo widget\n### 4.11) Undo\n## Ghi chú\n\
                      ## GHI CHÚ\n## Appendix\n## Appendix\n## 2024 plan\n";
        let sections = outline(source);
        let index = HeadingIndex::new(&sections);
        let found = |query: &str| -> Vec<&str> {
            index
                .find(query)
                .into_iter()
                .map(|i| sections[i].text.as_str())
                .collect()
        };
        let saved = vec!["4.10 Lệnh lưu theo widget"];
        for query in [
            "4.10",
            " 4.10 Lệnh lưu theo widget ## ",
            "4.10 lệnh lưu THEO widget",
            "4.10 Lệnh lưu…",
        ] {
            assert_eq!(found(query), saved, "{query}");
        }
        assert_eq!(found("4.1"), ["4.1 Load"]);
        assert_eq!(found("### 4.10 Lệnh lưu theo widget"), saved);
        assert_eq!(found(" ## 4.10"), saved);
        assert!(found("##4.10").is_empty());
        assert_eq!(found("4"), ["4. Widgets"]);
        assert_eq!(found("4.11"), ["4.11) Undo"]);
        // Exact text wins over the case-insensitive twin.
        assert_eq!(found("Ghi chú"), ["Ghi chú"]);
        assert_eq!(found("ghi chú"), ["Ghi chú", "GHI CHÚ"]);
        assert_eq!(found("appen"), ["Appendix", "Appendix"]);
        for query in ["", "##", "Ap", "202", "4.2", "không-có", "…"] {
            assert!(found(query).is_empty(), "{query}");
        }
    }

    #[test]
    fn markdown_outline_synthetic_39_heading_fixture_exact_ranges_and_determinism() {
        let sections = outline(SYNTHETIC_INTEGRATION_DOC);
        let repeated = outline(SYNTHETIC_INTEGRATION_DOC);
        assert_eq!(sections, repeated, "outline must be deterministic");
        assert_eq!(sections.len(), 39);

        let expected = vec![
            sec(1, "Tài liệu tích hợp tổng hợp", 7, 135),
            sec(2, "1. Mục tiêu và phạm vi", 12, 20),
            sec(3, "1.1 Đối tượng sử dụng", 15, 16),
            sec(3, "1.2 Thuật ngữ chính", 18, 20),
            sec(2, "2. Xác thực và phân quyền", 22, 32),
            sec(3, "2.1 Chuỗi tiêu đề HTTP", 25, 29),
            sec(3, "2.2 Gia hạn phiên", 31, 32),
            sec(2, "3. Mô hình dữ liệu", 34, 41),
            sec(3, "3.1 Thực thể bài học", 37, 38),
            sec(3, "3.2 Thực thể thành phần", 40, 41),
            sec(2, "4. Danh mục API đồng bộ", 43, 83),
            sec(3, "4.1 Tải danh sách gốc", 46, 47),
            sec(3, "4.2 Tải chi tiết theo mã", 49, 50),
            sec(3, "4.3 Tạo bản ghi mới", 52, 53),
            sec(3, "4.4 Cập nhật tiêu đề", 55, 56),
            sec(3, "4.5 Sắp xếp thứ tự mục", 58, 59),
            sec(3, "4.6 Nhân bản nhánh nội dung", 61, 62),
            sec(3, "4.7 Xoá mềm bản ghi", 64, 65),
            sec(3, "4.8 Khôi phục từ thùng rác", 67, 68),
            sec(3, "4.9 Xuất gói dữ liệu", 70, 74),
            sec(3, "4.10 Lệnh lưu theo widget", 76, 83),
            sec(4, "4.10.1 Cấu trúc tải trọng", 79, 80),
            sec(4, "4.10.2 Phản hồi xung đột phiên bản", 82, 83),
            sec(2, "5. Luồng sự kiện thời gian thực", 85, 94),
            sec(3, "5.1 Tái kết nối tự động", 88, 90),
            sec(3, "5.2 Đồng bộ trạng thái ngoại tuyến", 92, 94),
            sec(2, "6. Kiểm thử và xác minh", 96, 103),
            sec(3, "6.1 Kiểm thử hợp đồng", 99, 100),
            sec(3, "6.2 Kiểm thử hiệu năng", 102, 103),
            sec(2, "7. Vận hành và giám sát", 105, 109),
            sec(3, "7.1 Nhật ký có cấu trúc", 108, 109),
            sec(2, "8. Phụ lục triển khai", 111, 130),
            sec(3, "8.1 Biến môi trường", 114, 115),
            sec(3, "8.2 Ma trận tương thích", 117, 118),
            sec(3, "8.3 Quy trình khôi phục sự cố", 120, 121),
            sec(3, "8.4 Kiểm tra sau triển khai", 123, 124),
            sec(3, "8.5 Giới hạn tốc độ", 126, 127),
            sec(3, "8.6 Lịch trình chuyển đổi", 129, 130),
            sec(2, "Ghi chú cuối tài liệu", 132, 135),
        ];

        assert_eq!(sections, expected);
    }
}
