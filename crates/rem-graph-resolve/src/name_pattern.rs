//! Patterns that name an identifier, matched without compiling one per name.
//!
//! `\bsvc\b\s*=\s*new\s+(T)` costs a millisecond and half a megabyte to
//! compile, once for every name resolution asks about. Split around the name
//! it is a literal search with fixed regexes on either side, each compiled
//! once for the process: `HEAD` must end where the name starts, `TAIL` must
//! start where it ends. The answer is the whole pattern's (`shapes_agree_with_
//! the_patterns_they_replace`).

use std::cmp::Reverse;
use std::sync::LazyLock;

use regex::Regex;
use rem_graph_core::types::Language;

use crate::member_types::TYPE_ARGS;
use crate::name_matcher::{is_regex_word_char, lua_annotation_is_method_call, occurrences};

/// What must hold where the name meets its surroundings.
#[derive(Clone, Copy)]
enum Edge {
    /// Nothing: the head or tail says all there is.
    Any,
    /// `\b`.
    Word,
    /// `(?-u:\b)`.
    AsciiWord,
}

impl Edge {
    fn holds(self, text: &str, at: usize) -> bool {
        let word: fn(char) -> bool = match self {
            Self::Any => return true,
            Self::Word => is_regex_word_char,
            Self::AsciiWord => |c| c.is_ascii_alphanumeric() || c == '_',
        };
        text[..at].chars().next_back().is_some_and(word)
            != text[at..].chars().next().is_some_and(word)
    }
}

/// `HEAD name TAIL`, with at most one capture group in `HEAD` or `TAIL`.
pub(crate) struct Shape {
    /// Ends in `\z`.
    head: Part,
    before: Edge,
    after: Edge,
    /// Starts with `\A`.
    tail: Part,
    /// The name is written right after a quote, in any case (CFML's
    /// attributes).
    quoted_any_case: bool,
    /// What the text after the match must pass: the `regex` crate has no
    /// look-around.
    accepts: Option<fn(&str) -> bool>,
}

type Part = Option<LazyLock<Regex>>;

/// Where a match starts and ends, and what its group captured.
pub(crate) type Hit<'t> = (usize, usize, Option<&'t str>);

impl Shape {
    const fn new(head: Part, before: Edge, after: Edge, tail: Part) -> Self {
        Self {
            head,
            before,
            after,
            tail,
            quoted_any_case: false,
            accepts: None,
        }
    }

    const fn checked(mut self, accepts: fn(&str) -> bool) -> Self {
        self.accepts = Some(accepts);
        self
    }

    const fn quoted_any_case(mut self) -> Self {
        self.quoted_any_case = true;
        self
    }

    /// Each match of the pattern for `name`, with where its name starts.
    fn hits<'a, 't: 'a>(
        &'a self,
        text: &'t str,
        name: &'a str,
    ) -> impl Iterator<Item = (usize, Hit<'t>)> + 'a {
        let literal = (!self.quoted_any_case)
            .then(|| occurrences(text, name).map(move |at| (at, at + name.len())));
        let quoted = self.quoted_any_case.then(|| quoted_any_case(text, name));
        literal
            .into_iter()
            .flatten()
            .chain(quoted.into_iter().flatten())
            .filter_map(move |(at, end)| {
                if !self.before.holds(text, at) || !self.after.holds(text, end) {
                    return None;
                }
                let (mut start, mut stop) = (at, end);
                let mut captured = None;
                if let Some(tail) = &self.tail {
                    let found = tail.captures(&text[end..])?;
                    stop = end + found.get(0)?.end();
                    captured = found.get(1).map(|m| m.as_str());
                }
                if let Some(head) = &self.head {
                    let found = head.captures(&text[..at])?;
                    start = found.get(0)?.start();
                    captured = found.get(1).map(|m| m.as_str()).or(captured);
                }
                Some((at, (start, stop, captured)))
            })
    }

    /// The leftmost match, as `Regex::captures` of the whole pattern.
    pub(crate) fn find<'t>(&self, text: &'t str, name: &str) -> Option<Hit<'t>> {
        let mut hits = self.hits(text, name);
        let found = match &self.head {
            // Without a head a match starts at its name, so the first is
            // leftmost.
            None => hits.next(),
            // A greedy `[^>]*` before a quoted name takes the last one.
            Some(_) if self.quoted_any_case => {
                hits.min_by_key(|&(at, (start, ..))| (start, Reverse(at)))
            }
            // A head can reach back past an earlier name.
            Some(_) => hits.min_by_key(|&(_, (start, ..))| start),
        };
        found.map(|(_, hit)| hit)
    }

    /// What the leftmost match captures, when it passes the shape's check.
    pub(crate) fn captured<'t>(&self, text: &'t str, name: &str) -> Option<&'t str> {
        let (_, end, captured) = self.find(text, name)?;
        self.accepts
            .is_none_or(|accepts| accepts(&text[end..]))
            .then_some(captured)?
    }

    pub(crate) fn matches(&self, text: &str, name: &str) -> bool {
        self.hits(text, name).next().is_some()
    }
}

/// Where `text` writes `name`, in any case, right after a quote.
fn quoted_any_case<'a, 't: 'a>(
    text: &'t str,
    name: &'a str,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    text.match_indices(['"', '\''])
        .filter_map(move |(quote, _)| {
            let at = quote + 1;
            let mut rest = text[at..].chars();
            name.chars()
                .all(|expected| {
                    rest.next()
                        .is_some_and(|c| c.to_lowercase().eq(expected.to_lowercase()))
                })
                .then(|| (at, text.len() - rest.as_str().len()))
        })
}

macro_rules! fixed {
    ($($part:expr),+) => {
        Some(LazyLock::new(|| {
            Regex::new(&[$($part),+].concat()).expect("a fixed name pattern")
        }))
    };
}

/// `\bname\b` and then `tail`.
macro_rules! name_then {
    ($tail:expr) => {
        Shape::new(None, Edge::Word, Edge::Word, fixed!($tail))
    };
}

/// `head`, which ends right where the name starts, then the name and `tail`.
macro_rules! head_then_name {
    (($($head:expr),+), $after:expr, $tail:expr) => {
        Shape::new(fixed!($($head),+), Edge::Any, $after, fixed!($tail))
    };
}

// The receiver-type patterns, each language's most specific first: the type a
// local's or typed parameter's declaration gives the receiver, in group 1.

static ECMASCRIPT_RECEIVER: [Shape; 2] = [
    name_then!(r"\A\s*=\s*new\s+([A-Za-z_$][\w.$]*)"),
    name_then!(r"\A\s*:\s*([A-Z][\w.$]*)"),
];

/// A generic or array type (`Pair<L, R> pair`, `String[] args`) and an
/// enhanced-for variable (upstream #2171).
static JAVA_RECEIVER: [Shape; 3] = [
    name_then!(r"\A\s*=\s*new\s+([A-Za-z_][\w.]*)"),
    head_then_name!(
        (r"\b([A-Z][\w.]*)\s*", TYPE_ARGS, r"\s+\z"),
        Edge::Word,
        r"\A\s*[=;,)]"
    ),
    head_then_name!(
        (
            r"\bfor\s*\(\s*(?:final\s+)?([A-Z][\w.]*)\s*",
            TYPE_ARGS,
            r"\s+\z"
        ),
        Edge::Any,
        r"\A\s*:"
    ),
];

/// A generic, nullable or array type (`List<string> names`, `JProperty? p`)
/// and a `foreach` variable (upstream #2171).
static CSHARP_RECEIVER: [Shape; 3] = [
    name_then!(r"\A\s*=\s*new\s+([A-Za-z_][\w.]*)"),
    head_then_name!(
        (r"\b([A-Z][\w.]*)\s*", TYPE_ARGS, r"\??\s+\z"),
        Edge::Word,
        r"\A\s*[=;,)]"
    ),
    head_then_name!(
        (r"\bforeach\s*\(\s*([A-Z][\w.]*)\s*", TYPE_ARGS, r"\??\s+\z"),
        Edge::Any,
        r"\A\s+in\b"
    ),
];

/// Kotlin and Swift: `name = Type(` and `name: Type`.
static CONSTRUCTED_OR_ANNOTATED_RECEIVER: [Shape; 2] = [
    name_then!(r"\A\s*=\s*([A-Z][\w.]*)\s*\("),
    name_then!(r"\A\s*:\s*([A-Z][\w.]*)"),
];

static PYTHON_RECEIVER: [Shape; 4] = [
    // `group = VLANGroup.objects.create(…)`: a Django manager call that
    // returns one instance of the model, not `filter` / `all` (a QuerySet;
    // upstream #2175).
    head_then_name!(
        (r"(?:^|;)\s*\z"),
        Edge::Any,
        r"\A\s*=\s*([A-Z]\w*)\.objects\.(?:create|get|first|last|latest|earliest|get_by_natural_key)\s*\("
    ),
    // `lg = Logger(...)`, a statement of its own (upstream #2169).
    head_then_name!((r"(?:^|;)\s*\z"), Edge::Any, r"\A\s*=\s*([A-Z][\w.]*)\s*\(")
        .checked(ends_its_statement),
    // Quoted forward references are ordinary Python annotations (and the
    // form `from __future__ import annotations` produces); the stricter shape
    // comes first so `obj: "pkg.Type"` reads as `obj: pkg.Type` (#1684).
    name_then!(r#"\A\s*:\s*["']([A-Z][\w.]*)["']"#),
    name_then!(r"\A\s*:\s*([A-Z][\w.]*)"),
];

/// A Python `name = Cls(…)` is a statement of its own: one whose line goes on
/// to end in a comma is a keyword argument inside a call
/// (`prefix=IPNetwork(…),`, upstream #2169 `(?![^\n]*,\s*$)`).
fn ends_its_statement(after: &str) -> bool {
    let line = &after[..after.find('\n').unwrap_or(after.len())];
    !line
        .rfind(',')
        .is_some_and(|comma| line[comma + 1..].trim().is_empty())
}

/// `FMResultSet *rs = …`, `NSString * _Nullable name;`, a block's
/// `^(FMResultSet *rs)`, never a function `Foo *rs(void)` (upstream's
/// `(?!\s*\()`, read here as the character after the name), and a method
/// parameter, `- (void)read:(nullable FMResultSet *)rs` (upstream #2150).
static OBJC_RECEIVER: [Shape; 2] = [
    head_then_name!(
        (r"\b([A-Z]\w*)\s*(?:<[^<>;]*>\s*)?\*\s*(?:(?:_Nullable|_Nonnull|__strong|__weak|__unsafe_unretained|const)\s+)*\z"),
        Edge::Word,
        r"\A(?:\s*$|\s*[^\s(])"
    ),
    Shape::new(
        fixed!(
            r"\(\s*(?:(?:nullable|nonnull|__kindof)\s+)*([A-Z]\w*)\s*(?:<[^<>)]*>\s*)?\*[^)]*\)\s*\z"
        ),
        Edge::Any,
        Edge::Word,
        None,
    ),
];

/// CFML (upstream #1155): `svc = new UserService()` / `new
/// path.to.UserService()` (the type is the last segment; the path tells
/// same-named components apart, `cfml_scope::typed_receiver_call`),
/// `createObject("component", "path.to.X")` and the one-argument
/// `createObject("path.to.X")`, a typed cfscript parameter (`required
/// UserService svc`; CFML's built-in types are lowercase by convention), a
/// `<cfargument>` and a component `property` (WireBox's `inject` included),
/// either attribute order. The scan reads raw lines, so tag markup
/// (`<cfset svc = new X()>`) matches too.
static CFML_RECEIVER: [Shape; 8] = [
    name_then!(r"\A\s*=\s*new\s+([A-Za-z_][\w.]*)"),
    name_then!(r#"\A\s*=\s*[Cc]reate[Oo]bject\s*\(\s*["']component["']\s*,\s*["']([\w.]+)["']"#),
    name_then!(r#"\A\s*=\s*[Cc]reate[Oo]bject\s*\(\s*["']([\w.]+)["']\s*\)"#),
    head_then_name!((r"\b([A-Z][\w.]*)\s+\z"), Edge::Word, r"\A\s*[=;,)]"),
    head_then_name!(
        (r#"(?i)\bcfargument[^>\n]*\bname\s*=\s*["']\z"#),
        Edge::Any,
        r#"(?i)\A["'][^>\n]*\btype\s*=\s*["']([\w.]+)["']"#
    )
    .quoted_any_case(),
    head_then_name!(
        (r#"(?i)\bcfargument[^>\n]*\btype\s*=\s*["']([\w.]+)["'][^>\n]*\bname\s*=\s*["']\z"#),
        Edge::Any,
        r#"\A["']"#
    )
    .quoted_any_case(),
    head_then_name!(
        (r#"(?i)\b(?:cf)?property\b[^;\n]*\bname\s*=\s*["']\z"#),
        Edge::Any,
        r#"(?i)\A["'][^;\n]*\b(?:type|inject)\s*=\s*["']([\w.]+)["']"#
    )
    .quoted_any_case(),
    head_then_name!(
        (r#"(?i)\b(?:cf)?property\b[^;\n]*\b(?:type|inject)\s*=\s*["']([\w.]+)["'][^;\n]*\bname\s*=\s*["']\z"#),
        Edge::Any,
        r#"\A["']"#
    )
    .quoted_any_case(),
];

static RUST_RECEIVER: [Shape; 2] = [
    head_then_name!(
        (r"\blet\s+(?:mut\s+)?\z"),
        Edge::Word,
        r"\A(?:\s*:[^=]+)?\s*=\s*&?(?:mut\s+)?([A-Z]\w*)"
    ),
    Shape::new(
        None,
        Edge::Word,
        Edge::Any,
        fixed!(r"\A\s*:\s*&?(?:mut\s+)?([A-Z]\w*)"),
    ),
];

static GO_RECEIVER: [Shape; 4] = [
    name_then!(r"\A\s*:=\s*&?([A-Za-z_][\w.]*)\s*\{"),
    head_then_name!((r"\bvar\s+\z"), Edge::Any, r"\A\s+\*?([A-Za-z_][\w.]*)"),
    // A method receiver or parameter of an unexported type, `func (s
    // *server)`, `func (c *cache[T])`, `func handle(h *handler)`, a line of a
    // multi-line parameter list or `var (…)` block: a lowercase type only
    // where a parameter list puts it, after `(`, `,` or nothing and before
    // `,`, `)` or the line's end (upstream #2323).
    head_then_name!(
        (r"(?:^|[(,])\s*\z"),
        Edge::Any,
        r"\A\s+\*?([a-z_]\w*)\s*(?:\[[^\]]*\])?\s*(?:[,)]|$)"
    ),
    Shape::new(
        None,
        Edge::Word,
        Edge::Any,
        fixed!(r"\A\s+\*?([A-Z][\w.]*)"),
    ),
];

static RUBY_RECEIVER: [Shape; 1] = [name_then!(r"\A\s*=\s*([A-Z][\w:]*)\.new\b")];

static SCALA_RECEIVER: [Shape; 2] = [
    name_then!(r"\A\s*=\s*(?:new\s+)?([A-Z][\w.]*)"),
    name_then!(r"\A\s*:\s*([A-Z][\w.]*)"),
];

static DART_RECEIVER: [Shape; 2] = [
    name_then!(r"\A\s*=\s*([A-Z][\w.]*)\s*\("),
    head_then_name!((r"\b([A-Z][\w.]*)\s+\z"), Edge::Word, r"\A\s*[=;,)]"),
];

static PHP_RECEIVER: [Shape; 2] = [
    head_then_name!(
        (r"\$?\z"),
        Edge::Word,
        r"\A\s*=\s*new\s+([A-Za-z_\\][\w\\]*)"
    ),
    Shape::new(
        fixed!(r"\b([A-Za-z_\\][\w\\]*)\s+&?\$\z"),
        Edge::Any,
        Edge::Word,
        None,
    ),
];

/// The PHP `$this->prop` declarations that name its type, for the property
/// `prop`: a typed property or promoted constructor parameter (`private
/// readonly ?Foo $prop`) and `$this->prop = new Foo()`.
pub(crate) static PHP_PROPERTY: [Shape; 2] = [
    Shape::new(
        fixed!(
            r"\b(?:(?:private|protected|public|readonly|static|final)(?:\(set\))?\s+)+\??([A-Za-z_\\][\w\\]*)\s+&?\$\z"
        ),
        Edge::Any,
        Edge::Word,
        None,
    ),
    head_then_name!(
        (r"\$this->\z"),
        Edge::Word,
        r"\A\s*=\s*new\s+([A-Za-z_\\][\w\\]*)"
    ),
];

/// PHP `$this->prop = $var`, capturing `var`.
pub(crate) static PHP_PROPERTY_ASSIGNMENT: Shape =
    head_then_name!((r"\$this->\z"), Edge::Word, r"\A\s*=\s*\$(\w+)\b");

static LUA_RECEIVER: [Shape; 3] = [
    name_then!(r"\A\s*=\s*([A-Z]\w*)\.new\b"),
    name_then!(r"\A\s*=\s*([A-Z]\w*)\s*\("),
    name_then!(r"\A\s*:\s*([A-Z][\w.]*)").checked(is_lua_annotation),
];

/// `lg:Log()` is byte-identical to the Luau annotation `lg: Logger`, so the
/// call form is rejected (#1124).
fn is_lua_annotation(after: &str) -> bool {
    !lua_annotation_is_method_call(after, 0)
}

static R_RECEIVER: [Shape; 1] = [name_then!(r"\A\s*(?:<-|<<-|=)\s*([A-Z][\w.]*)\$new\b")];

static PASCAL_RECEIVER: [Shape; 2] = [
    name_then!(r"\A\s*:\s*([A-Z]\w*)"),
    name_then!(r"\A\s*:=\s*([A-Z][\w.]*)\.Create\b"),
];

/// The receiver-type patterns of `language`: none for one without them (C++
/// has an inferrer of its own).
pub(crate) fn receiver_shapes(language: Language) -> &'static [Shape] {
    match language {
        Language::TypeScript | Language::Tsx | Language::JavaScript | Language::Jsx => {
            &ECMASCRIPT_RECEIVER
        }
        Language::Java => &JAVA_RECEIVER,
        Language::CSharp => &CSHARP_RECEIVER,
        Language::Kotlin | Language::Swift => &CONSTRUCTED_OR_ANNOTATED_RECEIVER,
        Language::Python => &PYTHON_RECEIVER,
        Language::ObjC => &OBJC_RECEIVER,
        Language::Cfml => &CFML_RECEIVER,
        Language::Rust => &RUST_RECEIVER,
        Language::Go => &GO_RECEIVER,
        Language::Ruby => &RUBY_RECEIVER,
        Language::Scala => &SCALA_RECEIVER,
        Language::Dart => &DART_RECEIVER,
        Language::Php => &PHP_RECEIVER,
        Language::Lua | Language::Luau => &LUA_RECEIVER,
        Language::R => &R_RECEIVER,
        Language::Pascal => &PASCAL_RECEIVER,
        _ => &[],
    }
}

/// A C# local or parameter declared with a keyword type, capturing it.
pub(crate) static CSHARP_KEYWORD_LOCAL: Shape = head_then_name!(
    (r"(?-u:\b)(string|object|int|long|short|byte|bool|char|double|float|decimal|uint|ulong|ushort|sbyte)\??\s+\z"),
    Edge::AsciiWord,
    r"\A\s*[=;,)]"
);

// A member's declared type (`member_types::member_type_in_lines`).

/// Kotlin and Swift: `val name: Type`.
pub(crate) static KEYWORD_MEMBER: Shape = head_then_name!(
    (r"(?-u:\b)(?:val|var|let)\s+\z"),
    Edge::Any,
    r"\A\s*:\s*([A-Z][A-Za-z0-9_.]*)"
);

/// `Type name;`, `=`, `,`, `)` or a property's `{`.
pub(crate) static TYPED_MEMBER: Shape = head_then_name!(
    (
        r"(?:^|[\s(,])([A-Za-z_][A-Za-z0-9_.]*)\s*",
        TYPE_ARGS,
        r"\??\s+\z"
    ),
    Edge::Any,
    r"\A\s*(?:[=;,)]|\{)"
);

/// What binds a name inside a C#, Java or Kotlin function
/// (`member_types::binds_name_itself`): any one of these.
pub(crate) static BINDS_NAME: [Shape; 5] = [
    // `var x`, `out T x`, `foreach (T x`.
    Shape::new(
        fixed!(
            r"(?-u:\b)(?:var|val|let|out\s+[A-Za-z0-9_.<>?]+|foreach\s*\(\s*[A-Za-z0-9_.<>?,\s]+?)\s+\z"
        ),
        Edge::Any,
        Edge::AsciiWord,
        None,
    ),
    // `for (T x :`.
    head_then_name!((r"(?-u:\b)for\s*\([^;)]*\s\z"), Edge::Any, r"\A\s*:"),
    // `x =>`.
    Shape::new(None, Edge::AsciiWord, Edge::Any, fixed!(r"\A\s*=>")),
    // `(x, y) =>`.
    head_then_name!((r"[(,]\s*\z"), Edge::Any, r"\A\s*(?:,[^()]*)?\)\s*=>"),
    // `x, y ->`.
    Shape::new(
        None,
        Edge::AsciiWord,
        Edge::Any,
        fixed!(r"\A\s*(?:,[^{}]*)?->"),
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    const TOKENS: &[&str] = &[
        " ",
        " ",
        " ",
        " ",
        "\n",
        "x",
        "x",
        "xs",
        "$x",
        "é",
        "_",
        "Foo",
        "foo",
        "a",
        "b",
        "new",
        "=",
        ":",
        ";",
        ",",
        "(",
        ")",
        "{",
        "}",
        "<",
        ">",
        "[",
        "]",
        "?",
        ".",
        "=>",
        "->",
        "for",
        "foreach",
        "final",
        "in",
        "var",
        "val",
        "let",
        "out",
        "|",
        "&",
        "*",
        "^",
        "\\",
        "$",
        "\"",
        "'",
        ":=",
        "<-",
        "mut",
        ".new",
        ".Create",
        "$new",
        ".objects.create(",
        "_Nullable",
        "nullable",
        "cfargument",
        "property",
        "name",
        "type",
        "inject",
        "createObject",
        "component",
        "private",
        "readonly",
        "(set)",
        "$this->",
        "string",
        "int",
        "void",
        "const",
    ];

    /// Declarations the shapes are for, so the random text is built around
    /// matches and not only around misses.
    const LINES: &[&str] = &[
        "x = new Foo()",
        "x: Foo",
        "Foo x;",
        "Map<String, List<Foo>> x =",
        "Foo[] x)",
        "for (final Foo x :",
        "foreach (Foo? x in xs)",
        "val x: Foo",
        "var x = Foo(",
        "out Foo x",
        "(x, b) =>",
        "x, b ->",
        "A x, B x;",
        // The head of the second name reaches back past the first, which
        // matches on its own: the leftmost match is the second's.
        "A<B x, C> x;",
        "A<B x, C> x)",
        ";x = Foo.objects.create(",
        "x = Foo(a),",
        "x = Foo(a)\n",
        "x: \"a.Foo\"",
        "x: 'Foo'",
        "x := Foo.Create",
        "Foo<A> * _Nullable x;",
        "Foo *x(",
        "(nullable Foo *)x",
        "x = createObject(\"component\", \"a.Foo\")",
        "x = CreateObject('a.Foo')",
        "<cfargument name=\"x\" type=\"a.Foo\">",
        "<CFARGUMENT type='Foo' NAME='x'>",
        "cfargument name='x' name=\"x\" type='A' type='B'",
        "cfargument type='A' name='x' type='B' name='x'",
        "property name=\"x\" inject=\"Foo\";",
        "<cfproperty type=\"Foo\" name=\"x\">",
        "property type='A' name='x' inject='B' name='x'",
        "let mut x: a::B = &mut Foo::new()",
        "x: &mut Foo",
        "x := &a.Foo{",
        "var x *Foo",
        "func (x *server[T]) Run()",
        "(a, x foo)",
        "x Foo",
        "x = a::Foo.new",
        "x = new a.Foo",
        "$x = new \\A\\Foo",
        "Foo &$x",
        "private(set) readonly ?Foo $x",
        "$this->x = new Foo",
        "$this->x = $foo",
        "x = Foo.new()",
        "x:Foo()",
        "x <- Foo$new(",
        "x := a.Foo.Create",
        "string? x =",
    ];

    /// Deterministic texts: tokens and declaration pieces in random order.
    fn texts() -> impl Iterator<Item = String> {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = move |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % bound as u64) as usize
        };
        let random = std::iter::repeat_with(move || {
            (0..1 + next(14))
                .map(|_| {
                    if next(3) == 0 {
                        LINES[next(LINES.len())]
                    } else {
                        TOKENS[next(TOKENS.len())]
                    }
                })
                .collect::<String>()
        });
        LINES
            .iter()
            .map(|line| line.to_string())
            .chain(random.take(4_000))
    }

    /// The whole patterns each shape replaces, for the escaped name `r`.
    fn replaced(r: &str) -> Vec<(&'static Shape, String)> {
        let t = TYPE_ARGS;
        let by_language: [(Language, Vec<String>); 15] = [
            (
                Language::TypeScript,
                vec![
                    format!(r"\b{r}\b\s*=\s*new\s+([A-Za-z_$][\w.$]*)"),
                    format!(r"\b{r}\b\s*:\s*([A-Z][\w.$]*)"),
                ],
            ),
            (
                Language::Java,
                vec![
                    format!(r"\b{r}\b\s*=\s*new\s+([A-Za-z_][\w.]*)"),
                    format!(r"\b([A-Z][\w.]*)\s*{t}\s+{r}\b\s*[=;,)]"),
                    format!(r"\bfor\s*\(\s*(?:final\s+)?([A-Z][\w.]*)\s*{t}\s+{r}\s*:"),
                ],
            ),
            (
                Language::CSharp,
                vec![
                    format!(r"\b{r}\b\s*=\s*new\s+([A-Za-z_][\w.]*)"),
                    format!(r"\b([A-Z][\w.]*)\s*{t}\??\s+{r}\b\s*[=;,)]"),
                    format!(r"\bforeach\s*\(\s*([A-Z][\w.]*)\s*{t}\??\s+{r}\s+in\b"),
                ],
            ),
            (
                Language::Kotlin,
                vec![
                    format!(r"\b{r}\b\s*=\s*([A-Z][\w.]*)\s*\("),
                    format!(r"\b{r}\b\s*:\s*([A-Z][\w.]*)"),
                ],
            ),
            (
                Language::Python,
                vec![
                    format!(
                        r"(?:^|;)\s*{r}\s*=\s*([A-Z]\w*)\.objects\.(?:create|get|first|last|latest|earliest|get_by_natural_key)\s*\("
                    ),
                    format!(r"(?:^|;)\s*{r}\s*=\s*([A-Z][\w.]*)\s*\("),
                    format!(r#"\b{r}\b\s*:\s*["']([A-Z][\w.]*)["']"#),
                    format!(r"\b{r}\b\s*:\s*([A-Z][\w.]*)"),
                ],
            ),
            (
                Language::ObjC,
                vec![
                    format!(
                        r"\b([A-Z]\w*)\s*(?:<[^<>;]*>\s*)?\*\s*(?:(?:_Nullable|_Nonnull|__strong|__weak|__unsafe_unretained|const)\s+)*{r}\b(?:\s*$|\s*[^\s(])"
                    ),
                    format!(
                        r"\(\s*(?:(?:nullable|nonnull|__kindof)\s+)*([A-Z]\w*)\s*(?:<[^<>)]*>\s*)?\*[^)]*\)\s*{r}\b"
                    ),
                ],
            ),
            (
                Language::Cfml,
                vec![
                    format!(r"\b{r}\b\s*=\s*new\s+([A-Za-z_][\w.]*)"),
                    format!(
                        r#"\b{r}\b\s*=\s*[Cc]reate[Oo]bject\s*\(\s*["']component["']\s*,\s*["']([\w.]+)["']"#
                    ),
                    format!(r#"\b{r}\b\s*=\s*[Cc]reate[Oo]bject\s*\(\s*["']([\w.]+)["']\s*\)"#),
                    format!(r"\b([A-Z][\w.]*)\s+{r}\b\s*[=;,)]"),
                    format!(
                        r#"(?i)\bcfargument[^>\n]*\bname\s*=\s*["']{r}["'][^>\n]*\btype\s*=\s*["']([\w.]+)["']"#
                    ),
                    format!(
                        r#"(?i)\bcfargument[^>\n]*\btype\s*=\s*["']([\w.]+)["'][^>\n]*\bname\s*=\s*["']{r}["']"#
                    ),
                    format!(
                        r#"(?i)\b(?:cf)?property\b[^;\n]*\bname\s*=\s*["']{r}["'][^;\n]*\b(?:type|inject)\s*=\s*["']([\w.]+)["']"#
                    ),
                    format!(
                        r#"(?i)\b(?:cf)?property\b[^;\n]*\b(?:type|inject)\s*=\s*["']([\w.]+)["'][^;\n]*\bname\s*=\s*["']{r}["']"#
                    ),
                ],
            ),
            (
                Language::Rust,
                vec![
                    format!(
                        r"\blet\s+(?:mut\s+)?{r}\b(?:\s*:[^=]+)?\s*=\s*&?(?:mut\s+)?([A-Z]\w*)"
                    ),
                    format!(r"\b{r}\s*:\s*&?(?:mut\s+)?([A-Z]\w*)"),
                ],
            ),
            (
                Language::Go,
                vec![
                    format!(r"\b{r}\b\s*:=\s*&?([A-Za-z_][\w.]*)\s*\{{"),
                    format!(r"\bvar\s+{r}\s+\*?([A-Za-z_][\w.]*)"),
                    format!(r"(?:^|[(,])\s*{r}\s+\*?([a-z_]\w*)\s*(?:\[[^\]]*\])?\s*(?:[,)]|$)"),
                    format!(r"\b{r}\s+\*?([A-Z][\w.]*)"),
                ],
            ),
            (
                Language::Ruby,
                vec![format!(r"\b{r}\b\s*=\s*([A-Z][\w:]*)\.new\b")],
            ),
            (
                Language::Scala,
                vec![
                    format!(r"\b{r}\b\s*=\s*(?:new\s+)?([A-Z][\w.]*)"),
                    format!(r"\b{r}\b\s*:\s*([A-Z][\w.]*)"),
                ],
            ),
            (
                Language::Dart,
                vec![
                    format!(r"\b{r}\b\s*=\s*([A-Z][\w.]*)\s*\("),
                    format!(r"\b([A-Z][\w.]*)\s+{r}\b\s*[=;,)]"),
                ],
            ),
            (
                Language::Php,
                vec![
                    format!(r"\$?{r}\b\s*=\s*new\s+([A-Za-z_\\][\w\\]*)"),
                    format!(r"\b([A-Za-z_\\][\w\\]*)\s+&?\${r}\b"),
                ],
            ),
            (
                Language::Lua,
                vec![
                    format!(r"\b{r}\b\s*=\s*([A-Z]\w*)\.new\b"),
                    format!(r"\b{r}\b\s*=\s*([A-Z]\w*)\s*\("),
                    format!(r"\b{r}\b\s*:\s*([A-Z][\w.]*)"),
                ],
            ),
            (
                Language::R,
                vec![format!(r"\b{r}\b\s*(?:<-|<<-|=)\s*([A-Z][\w.]*)\$new\b")],
            ),
        ];
        let mut pairs = Vec::new();
        for (language, patterns) in by_language {
            let shapes = receiver_shapes(language);
            assert_eq!(shapes.len(), patterns.len(), "{language:?}");
            pairs.extend(shapes.iter().zip(patterns));
        }
        let pascal = [
            format!(r"\b{r}\b\s*:\s*([A-Z]\w*)"),
            format!(r"\b{r}\b\s*:=\s*([A-Z][\w.]*)\.Create\b"),
        ];
        pairs.extend(receiver_shapes(Language::Pascal).iter().zip(pascal));
        let property = [
            format!(
                r"\b(?:(?:private|protected|public|readonly|static|final)(?:\(set\))?\s+)+\??([A-Za-z_\\][\w\\]*)\s+&?\${r}\b"
            ),
            format!(r"\$this->{r}\b\s*=\s*new\s+([A-Za-z_\\][\w\\]*)"),
        ];
        pairs.extend(PHP_PROPERTY.iter().zip(property));
        pairs.extend([
            (
                &PHP_PROPERTY_ASSIGNMENT,
                format!(r"\$this->{r}\b\s*=\s*\$(\w+)\b"),
            ),
            (
                &CSHARP_KEYWORD_LOCAL,
                format!(
                    r"(?-u:\b)(string|object|int|long|short|byte|bool|char|double|float|decimal|uint|ulong|ushort|sbyte)\??\s+{r}(?-u:\b)\s*[=;,)]"
                ),
            ),
            (
                &KEYWORD_MEMBER,
                format!(r"(?-u:\b)(?:val|var|let)\s+{r}\s*:\s*([A-Z][A-Za-z0-9_.]*)"),
            ),
            (
                &TYPED_MEMBER,
                format!(
                    r"(?:^|[\s(,])([A-Za-z_][A-Za-z0-9_.]*)\s*{t}\??\s+{r}\s*(?:[=;,)]|\{{)"
                ),
            ),
        ]);
        pairs
    }

    /// The differential test below applies each shape's own check, so what the
    /// check refuses is pinned here: a keyword argument is no assignment.
    #[test]
    fn a_python_keyword_argument_types_nothing() {
        let constructed = &PYTHON_RECEIVER[1];
        assert_eq!(
            constructed.captured("net = IPNetwork(a)", "net"),
            Some("IPNetwork")
        );
        assert_eq!(constructed.captured("net = IPNetwork(a),", "net"), None);
    }

    #[test]
    fn shapes_agree_with_the_patterns_they_replace() {
        for name in ["x", "$x", "x$", "xs", "é"] {
            let r = regex::escape(name);
            let pairs: Vec<(&Shape, Regex)> = replaced(&r)
                .into_iter()
                .map(|(shape, pattern)| (shape, Regex::new(&pattern).unwrap()))
                .collect();
            let w = "[A-Za-z0-9_]";
            let binds = Regex::new(&format!(
                r"(?-u:\b)(?:var|val|let|out\s+[{w}.<>?]+|foreach\s*\(\s*[{w}.<>?,\s]+?)\s+{r}(?-u:\b)|(?-u:\b)for\s*\([^;)]*\s{r}\s*:|(?-u:\b){r}\s*=>|[(,]\s*{r}\s*(?:,[^()]*)?\)\s*=>|(?-u:\b){r}\s*(?:,[^{{}}]*)?->"
            ))
            .unwrap();
            let mut matched = vec![0usize; pairs.len()];
            let mut bound = 0usize;
            for text in texts() {
                // The same text with `x` standing for the name under test.
                let text = text.replace('x', name);
                for (index, (shape, pattern)) in pairs.iter().enumerate() {
                    let whole = pattern.captures(&text);
                    // What the pattern captures, its check applied.
                    let expected = whole.as_ref().and_then(|found| {
                        let end = found.get(0).unwrap().end();
                        shape
                            .accepts
                            .is_none_or(|accepts| accepts(&text[end..]))
                            .then(|| found.get(1))?
                    });
                    matched[index] += usize::from(whole.is_some());
                    assert_eq!(
                        (
                            shape.find(&text, name).map(|(start, ..)| start),
                            shape.captured(&text, name)
                        ),
                        (
                            whole.as_ref().map(|found| found.get(0).unwrap().start()),
                            expected.map(|group| group.as_str())
                        ),
                        "pattern {} on {text:?}",
                        pattern.as_str()
                    );
                }
                let expected = binds.is_match(&text);
                bound += usize::from(expected);
                assert_eq!(
                    BINDS_NAME.iter().any(|shape| shape.matches(&text, name)),
                    expected,
                    "binds {name:?} in {text:?}"
                );
            }
            // A shape no text matches would agree with anything. `\b` refuses
            // a name that starts or ends with `$` beside a space.
            if name == "x" {
                assert!(matched.iter().all(|&count| count > 10), "{matched:?}");
                assert!(bound > 10, "{bound}");
            }
        }
    }
}
