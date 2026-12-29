//! Code boxes: a text box of source code in a monospaced font, its keywords, strings, comments and
//! numbers coloured for its language, and optionally its lines highlighted step by step as
//! reveal.js's code blocks do (`1|3-5|8`, [`deckcraft_model::overlay::CODE_STEPS_TAG`]): the show
//! dims the other lines, and the PDF with steps, the reveal.js export and the beamer export follow.
//!
//! The box is a text box tagged with its language ([`TAG`]); each line is a paragraph and the
//! colours are its runs, so every export draws it as the slide does. The colours are worked out
//! again whenever the code changes ([`code.set`], and on leaving the box after typing in it).
//! The tokenizer is our own, from the languages' documented keywords, comments and strings.

use deckcraft_color::Rgba;
use deckcraft_geom::Xfrm;
use deckcraft_model::overlay::CODE_STEPS_TAG;
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::text::{AutoFit, Paragraph, Run, RunKind, RunProps, TextBody};
use deckcraft_model::{Geom, Shape, ShapeKind};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, has_selection, has_slide, rect_param, str_param};
use crate::{Result, Session};

/// The tag a code box carries: its language key.
pub const TAG: &str = "DECKTEX_CODE";
/// The tag of a code box whose lines are numbered: the first line's number.
pub const LINES_TAG: &str = "DECKTEX_CODE_LINES";
/// The language mark of a line number's run, so it is never taken for code (BCP 47: no
/// linguistic content, private use).
const NUMBER_LANG: &str = "zxx-x-linenumber";
/// The font code boxes are set in (shipped with DeckTeX).
pub const FONT: &str = "Liberation Mono";
const DEFAULT_SIZE: f64 = 14.0;

/// What a piece of code is, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    Keyword,
    String,
    Comment,
    Number,
}

/// A language's lexical shape: enough to colour it.
struct Lang {
    key: &'static str,
    name: &'static str,
    keywords: &'static [&'static str],
    line_comments: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    quotes: &'static [char],
    /// `\command` names are keywords (LaTeX).
    backslash_words: bool,
    /// A line starting with `#` is a keyword line (C's preprocessor).
    hash_directives: bool,
    /// `'` after a name, a closing bracket or a quote is a transpose, not a string (MATLAB).
    transpose: bool,
}

const LANGS: &[Lang] = &[
    Lang {
        key: "python",
        name: "Python",
        keywords: &[
            "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except",
            "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try",
            "while", "with", "yield", "match", "case", "self",
        ],
        line_comments: &["#"],
        block_comment: None,
        quotes: &['"', '\''],
        backslash_words: false,
        hash_directives: false,
        transpose: false,
    },
    Lang {
        key: "matlab",
        name: "MATLAB / Octave",
        keywords: &[
            "break",
            "case",
            "catch",
            "classdef",
            "continue",
            "else",
            "elseif",
            "end",
            "for",
            "function",
            "global",
            "if",
            "otherwise",
            "parfor",
            "persistent",
            "return",
            "spmd",
            "switch",
            "try",
            "while",
            "true",
            "false",
        ],
        line_comments: &["%"],
        block_comment: Some(("%{", "%}")),
        quotes: &['"', '\''],
        backslash_words: false,
        hash_directives: false,
        transpose: true,
    },
    Lang {
        key: "julia",
        name: "Julia",
        keywords: &[
            "abstract",
            "baremodule",
            "begin",
            "break",
            "catch",
            "const",
            "continue",
            "do",
            "else",
            "elseif",
            "end",
            "export",
            "false",
            "finally",
            "for",
            "function",
            "global",
            "if",
            "import",
            "in",
            "let",
            "local",
            "macro",
            "module",
            "mutable",
            "primitive",
            "quote",
            "return",
            "struct",
            "true",
            "try",
            "type",
            "using",
            "where",
            "while",
        ],
        line_comments: &["#"],
        block_comment: Some(("#=", "=#")),
        quotes: &['"'],
        backslash_words: false,
        hash_directives: false,
        transpose: true,
    },
    Lang {
        key: "r",
        name: "R",
        keywords: &["if", "else", "repeat", "while", "function", "for", "in", "next", "break", "return", "TRUE", "FALSE", "NULL", "Inf", "NaN", "NA"],
        line_comments: &["#"],
        block_comment: None,
        quotes: &['"', '\''],
        backslash_words: false,
        hash_directives: false,
        transpose: false,
    },
    Lang {
        key: "c",
        name: "C / C++",
        keywords: &[
            "auto",
            "break",
            "case",
            "char",
            "const",
            "continue",
            "default",
            "do",
            "double",
            "else",
            "enum",
            "extern",
            "float",
            "for",
            "goto",
            "if",
            "inline",
            "int",
            "long",
            "register",
            "return",
            "short",
            "signed",
            "sizeof",
            "static",
            "struct",
            "switch",
            "typedef",
            "union",
            "unsigned",
            "void",
            "volatile",
            "while",
            "bool",
            "true",
            "false",
            "class",
            "namespace",
            "template",
            "typename",
            "public",
            "private",
            "protected",
            "virtual",
            "override",
            "new",
            "delete",
            "this",
            "using",
            "nullptr",
            "constexpr",
            "auto",
            "try",
            "catch",
            "throw",
            "operator",
            "std",
        ],
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        quotes: &['"', '\''],
        backslash_words: false,
        hash_directives: true,
        transpose: false,
    },
    Lang {
        key: "rust",
        name: "Rust",
        keywords: &[
            "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in",
            "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true",
            "type", "unsafe", "use", "where", "while",
        ],
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        quotes: &['"'],
        backslash_words: false,
        hash_directives: false,
        transpose: false,
    },
    Lang {
        key: "javascript",
        name: "JavaScript / TypeScript",
        keywords: &[
            "async",
            "await",
            "break",
            "case",
            "catch",
            "class",
            "const",
            "continue",
            "debugger",
            "default",
            "delete",
            "do",
            "else",
            "export",
            "extends",
            "false",
            "finally",
            "for",
            "function",
            "if",
            "import",
            "in",
            "instanceof",
            "let",
            "new",
            "null",
            "return",
            "super",
            "switch",
            "this",
            "throw",
            "true",
            "try",
            "typeof",
            "undefined",
            "var",
            "void",
            "while",
            "with",
            "yield",
            "interface",
            "type",
            "enum",
            "implements",
        ],
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        quotes: &['"', '\'', '`'],
        backslash_words: false,
        hash_directives: false,
        transpose: false,
    },
    Lang {
        key: "bash",
        name: "Shell",
        keywords: &[
            "if", "then", "else", "elif", "fi", "case", "esac", "for", "while", "until", "do", "done", "in", "function", "return", "local", "export",
            "echo", "exit",
        ],
        line_comments: &["#"],
        block_comment: None,
        quotes: &['"', '\''],
        backslash_words: false,
        hash_directives: false,
        transpose: false,
    },
    Lang {
        key: "latex",
        name: "LaTeX",
        keywords: &[],
        line_comments: &["%"],
        block_comment: None,
        quotes: &[],
        backslash_words: true,
        hash_directives: false,
        transpose: false,
    },
    Lang {
        key: "plain",
        name: "Plain text",
        keywords: &[],
        line_comments: &[],
        block_comment: None,
        quotes: &[],
        backslash_words: false,
        hash_directives: false,
        transpose: false,
    },
];

/// The languages a code box can be in: key and name.
pub fn languages_list() -> impl Iterator<Item = (&'static str, &'static str)> {
    LANGS.iter().map(|l| (l.key, l.name))
}

fn lang(key: &str) -> Option<&'static Lang> {
    let key = key.trim().to_ascii_lowercase();
    let key = match key.as_str() {
        "py" => "python",
        "m" | "octave" => "matlab",
        "jl" => "julia",
        "cpp" | "c++" | "h" | "hpp" => "c",
        "rs" => "rust",
        "js" | "ts" | "typescript" => "javascript",
        "sh" | "shell" | "zsh" => "bash",
        "tex" => "latex",
        "text" | "txt" | "" => "plain",
        other => other,
    };
    LANGS.iter().find(|l| l.key == key)
}

/// The colour of each kind of code: our own palette, readable on the box's light background.
fn colour(kind: Kind) -> Rgba {
    match kind {
        Kind::Plain => Rgba::rgb(0x1F, 0x23, 0x28),
        Kind::Keyword => Rgba::rgb(0x6F, 0x2D, 0xBD),
        Kind::String => Rgba::rgb(0x0B, 0x7A, 0x3B),
        Kind::Comment => Rgba::rgb(0x6E, 0x77, 0x81),
        Kind::Number => Rgba::rgb(0xB3, 0x56, 0x00),
    }
}

/// `line` cut into coloured pieces; `in_block` carries a block comment from line to line.
fn tokens(lang: &Lang, line: &str, in_block: &mut bool) -> Vec<(String, Kind)> {
    let chars: Vec<char> = line.chars().collect();
    let mut out: Vec<(String, Kind)> = Vec::new();
    let mut push = |text: String, kind: Kind| match out.last_mut() {
        Some((t, k)) if *k == kind => t.push_str(&text),
        _ => out.push((text, kind)),
    };
    let rest = |i: usize| chars.get(i..).map(|c| c.iter().collect::<String>()).unwrap_or_default();
    let starts = |i: usize, pat: &str| rest(i).starts_with(pat);
    let mut i = 0;
    if lang.hash_directives && line.trim_start().starts_with('#') {
        push(line.to_owned(), Kind::Keyword);
        return out;
    }
    while i < chars.len() {
        if *in_block {
            let Some((_, close)) = lang.block_comment else {
                *in_block = false;
                continue;
            };
            let tail = rest(i);
            match tail.find(close) {
                Some(at) => {
                    let end = tail.get(..at + close.len()).unwrap_or(&tail).to_owned();
                    i += end.chars().count();
                    push(end, Kind::Comment);
                    *in_block = false;
                }
                None => {
                    push(tail, Kind::Comment);
                    i = chars.len();
                }
            }
            continue;
        }
        let Some(&c) = chars.get(i) else { break };
        if let Some((open, _)) = lang.block_comment
            && starts(i, open)
        {
            *in_block = true;
            push(open.to_owned(), Kind::Comment);
            i += open.chars().count();
            continue;
        }
        if lang.line_comments.iter().any(|m| starts(i, m)) {
            push(rest(i), Kind::Comment);
            break;
        }
        if lang.quotes.contains(&c) {
            let after_value = chars.get(..i).and_then(|before| before.iter().rev().find(|ch| !ch.is_whitespace()).copied());
            let transpose = lang.transpose
                && c == '\''
                && chars.get(i.wrapping_sub(1)).is_some_and(|p| !p.is_whitespace())
                && after_value.is_some_and(|p| p.is_alphanumeric() || matches!(p, ')' | ']' | '}' | '\'' | '_' | '.'));
            if !transpose {
                let mut j = i + 1;
                while let Some(&d) = chars.get(j) {
                    if d == '\\' {
                        j += 2;
                        continue;
                    }
                    j += 1;
                    if d == c {
                        break;
                    }
                }
                let end = j.min(chars.len());
                push(chars.get(i..end).map(|s| s.iter().collect()).unwrap_or_default(), Kind::String);
                i = end;
                continue;
            }
        }
        if lang.backslash_words && c == '\\' {
            let mut j = i + 1;
            while chars.get(j).is_some_and(|d| d.is_alphabetic() || *d == '@') {
                j += 1;
            }
            let end = j.max(i + 2).min(chars.len());
            push(chars.get(i..end).map(|s| s.iter().collect()).unwrap_or_default(), Kind::Keyword);
            i = end;
            continue;
        }
        if c.is_ascii_digit() && !chars.get(i.wrapping_sub(1)).is_some_and(|p| p.is_alphanumeric() || *p == '_') {
            let mut j = i;
            while chars.get(j).is_some_and(|d| d.is_ascii_alphanumeric() || *d == '.' || *d == '_') {
                j += 1;
            }
            push(chars.get(i..j).map(|s| s.iter().collect()).unwrap_or_default(), Kind::Number);
            i = j;
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let mut j = i;
            while chars.get(j).is_some_and(|d| d.is_alphanumeric() || *d == '_') {
                j += 1;
            }
            let word: String = chars.get(i..j).map(|s| s.iter().collect()).unwrap_or_default();
            let kind = if lang.keywords.contains(&word.as_str()) { Kind::Keyword } else { Kind::Plain };
            push(word, kind);
            i = j;
            continue;
        }
        push(c.to_string(), Kind::Plain);
        i += 1;
    }
    out
}

/// The text of `source` in language `key` as a code box's paragraphs, a line each, at `size`;
/// numbered from `first` when given.
pub fn paragraphs(key: &str, source: &str, size: f64, first: Option<u32>) -> Vec<Paragraph> {
    let lang = lang(key).or_else(|| lang("plain")).unwrap_or(&LANGS[0]);
    let props = |kind: Kind| RunProps {
        font: Some(FONT.to_owned()),
        size: Some(size),
        fill: Some(Fill::solid(ColorRef::rgb(colour(kind)))),
        italic: (kind == Kind::Comment).then_some(true),
        ..Default::default()
    };
    let mut in_block = false;
    let source = source.replace("\r\n", "\n").replace('\r', "\n").replace('\t', "    ");
    let lines: Vec<&str> = source.split('\n').collect();
    // Line numbers right-aligned in a column as wide as the last one, in a quiet grey.
    let width = first.map_or(0, |f| (f as usize + lines.len()).saturating_sub(1).to_string().len());
    let number = |n: u32| Run {
        text: format!("{n:>width$}  "),
        props: RunProps {
            fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0x9A, 0xA1, 0xA9)))),
            lang: Some(NUMBER_LANG.to_owned()),
            no_proof: Some(true),
            ..props(Kind::Plain)
        },
        kind: RunKind::Text,
    };
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| Paragraph {
            runs: first
                .map(|f| number(f.saturating_add(i as u32)))
                .into_iter()
                .chain(tokens(lang, line, &mut in_block).into_iter().map(|(text, kind)| Run { text, props: props(kind), kind: RunKind::Text }))
                .collect(),
            end_props: props(Kind::Plain),
            ..Default::default()
        })
        .collect()
}

/// The source code in a code box: its lines, as typed.
pub fn source_of(body: &TextBody) -> String {
    body.paragraphs
        .iter()
        .map(|p| p.runs.iter().filter(|r| r.props.lang.as_deref() != Some(NUMBER_LANG)).map(|r| r.text.replace('\u{b}', "\n")).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The language key of a code box.
pub fn language_of(shape: &Shape) -> Option<&str> {
    shape.tags.iter().find(|(k, _)| k == TAG).map(|(_, v)| v.as_str())
}

/// Colour `shape`'s code afresh for its language (a code box only), at the size its text has.
pub fn rehighlight(shape: &mut Shape) {
    let Some(key) = language_of(shape).map(str::to_owned) else { return };
    let first = first_number(shape);
    let Some(body) = shape.text.as_mut() else { return };
    let size = body.paragraphs.iter().flat_map(|p| &p.runs).find_map(|r| r.props.size).unwrap_or(DEFAULT_SIZE);
    let source = source_of(body);
    body.paragraphs = paragraphs(&key, &source, size, first);
}

/// The first line number of a code box whose lines are numbered.
pub fn first_number(shape: &Shape) -> Option<u32> {
    shape.tags.iter().find(|(k, _)| k == LINES_TAG).and_then(|(_, v)| v.trim().parse().ok())
}

/// `lineNumbers`: `true` numbers from 1, a number from that number, `false` none; absent: unchanged.
fn numbers_param(p: &Value) -> Option<Option<u32>> {
    match p.get("lineNumbers")? {
        Value::Bool(true) => Some(Some(1)),
        Value::Number(n) => Some(n.as_u64().and_then(|n| u32::try_from(n).ok())),
        _ => Some(None),
    }
}

fn set_tag(shape: &mut Shape, key: &str, value: Option<&str>) {
    shape.tags.retain(|(k, _)| k != key);
    if let Some(v) = value.filter(|v| !v.trim().is_empty()) {
        shape.tags.push((key.to_owned(), v.trim().to_owned()));
    }
}

/// A code box at `rect`: a light panel with a thin border, the code at `size` in [`FONT`].
pub fn code_shape(key: &str, source: &str, steps: Option<&str>, first: Option<u32>, size: f64, rect: Xfrm) -> Shape {
    let key = lang(key).map_or("plain", |l| l.key);
    let mut body = TextBody { paragraphs: paragraphs(key, source, size, first), ..Default::default() };
    body.body.wrap = Some(false);
    body.body.autofit = Some(AutoFit::Shape);
    for inset in [&mut body.body.inset_l, &mut body.body.inset_r] {
        *inset = Some(10.0);
    }
    for inset in [&mut body.body.inset_t, &mut body.body.inset_b] {
        *inset = Some(8.0);
    }
    let mut shape = Shape {
        xfrm: Some(rect),
        text_box: true,
        name: "Code".into(),
        fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0xF4, 0xF6, 0xF8)))),
        line: Some(Line::solid(ColorRef::rgb(Rgba::rgb(0xD0, 0xD7, 0xDE)), 0.75)),
        text: Some(body),
        geom: Geom::preset("rect"),
        ..Default::default()
    };
    set_tag(&mut shape, TAG, Some(key));
    set_tag(&mut shape, CODE_STEPS_TAG, steps);
    set_tag(&mut shape, LINES_TAG, first.map(|f| f.to_string()).as_deref());
    shape
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "insert.code",
            "Code",
            ["Insert", "Text"],
            None,
            "{language?: python|matlab|julia|r|c|rust|javascript|bash|latex|plain (code.languages), text?, steps?: \"1|3-5|8\" (the lines highlighted when the slide appears, then step by step; the others dimmed), lineNumbers?: bool|integer (the first line's number), size?: pt, rect?} → {id}: a code box, its code coloured for its language",
            has_slide,
            insert
        ),
        cmd!(
            "code.set",
            "Code Options",
            ["Insert", "Text"],
            None,
            "{language?, text?, steps?: \"1|3-5|8\" or \"\" for none, lineNumbers?: bool|integer (the first line's number), ids?}: change the selected code boxes' language, code or line highlights (a text box becomes a code box), and colour the code afresh",
            has_selection,
            set
        ),
        cmd!(query "code.languages", "Code Languages", [], None, "{} → [{key, name}]", super::always, languages),
    ]
}

fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    let key = str_param(p, "language").unwrap_or("python");
    let key = lang(key).ok_or_else(|| bad("insert.code", format!("unknown language `{key}`; see code.languages")))?.key;
    let text = str_param(p, "text").unwrap_or("");
    let size = p.get("size").and_then(Value::as_f64).filter(|v| v.is_finite() && *v > 1.0 && *v < 400.0).unwrap_or(DEFAULT_SIZE);
    let slide = s.doc()?.doc.slide_size;
    let rect = rect_param(p, "rect").unwrap_or(Xfrm::new(slide.width * 0.1, slide.height * 0.3, slide.width * 0.6, 60.0));
    let shape = code_shape(key, text, str_param(p, "steps"), numbers_param(p).flatten(), size, rect);
    let id = super::insert::add_shape(s, "insert.code", shape, true)?;
    super::text::fit_text_box(s, id)?;
    if text.is_empty() {
        // Start typing at once, as in a new text box.
        s.select(|_, sel| {
            sel.shapes = vec![id];
            sel.text = Some(crate::TextSel { shape: id, ..Default::default() });
        })?;
    }
    Ok(json!({"id": id}))
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let key = match str_param(p, "language") {
        Some(k) => Some(lang(k).ok_or_else(|| bad("code.set", format!("unknown language `{k}`; see code.languages")))?.key),
        None => None,
    };
    let text = str_param(p, "text").map(str::to_owned);
    let steps = p.get("steps").and_then(Value::as_str).map(str::to_owned);
    let numbers = numbers_param(p);
    super::edit_shapes(s, p, "code.set", move |sh| {
        if !matches!(sh.kind, ShapeKind::Shape) {
            return Ok(());
        }
        let key = key.or_else(|| language_of(sh).and_then(lang).map(|l| l.key)).unwrap_or("plain");
        set_tag(sh, TAG, Some(key));
        if let Some(steps) = &steps {
            set_tag(sh, CODE_STEPS_TAG, Some(steps));
        }
        if let Some(first) = numbers {
            set_tag(sh, LINES_TAG, first.map(|f| f.to_string()).as_deref());
        }
        if let Some(text) = &text {
            let size = sh.text.as_ref().and_then(|b| b.paragraphs.iter().flat_map(|p| &p.runs).find_map(|r| r.props.size)).unwrap_or(DEFAULT_SIZE);
            let first = first_number(sh);
            sh.text.get_or_insert_with(TextBody::default).paragraphs = paragraphs(key, text, size, first);
        } else {
            rehighlight(sh);
        }
        Ok(())
    })
}

fn languages(_s: &mut Session, _p: &Value) -> Result<Value> {
    Ok(json!(LANGS.iter().map(|l| json!({"key": l.key, "name": l.name})).collect::<Vec<_>>()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    fn kinds(key: &str, line: &str) -> Vec<(String, Kind)> {
        tokens(lang(key).unwrap(), line, &mut false)
    }

    fn kind_of(tokens: &[(String, Kind)], piece: &str) -> Kind {
        tokens.iter().find(|(t, _)| t.contains(piece)).map(|(_, k)| *k).unwrap_or_else(|| panic!("{piece} in {tokens:?}"))
    }

    #[test]
    fn code_is_coloured_by_what_it_is() {
        let py = kinds("python", "def f(x): return 'a#b' + 42  # done");
        assert_eq!(kind_of(&py, "def"), Kind::Keyword);
        assert_eq!(kind_of(&py, "'a#b'"), Kind::String, "a # in a string is no comment");
        assert_eq!(kind_of(&py, "42"), Kind::Number);
        assert_eq!(kind_of(&py, "# done"), Kind::Comment);
        assert_eq!(kind_of(&py, "f(x)"), Kind::Plain);
        // MATLAB: a quote after a value transposes; one after an operator starts a string.
        let m = kinds("matlab", "y = A' * x; s = 'text'; % note");
        assert_eq!(kind_of(&m, "'text'"), Kind::String);
        assert!(!m.iter().any(|(t, k)| *k == Kind::String && t.contains("* x")), "A' is a transpose: {m:?}");
        assert_eq!(kind_of(&m, "% note"), Kind::Comment);
        // A block comment runs on over lines.
        let c = lang("c").unwrap();
        let mut open = false;
        tokens(c, "int x; /* starts", &mut open);
        assert!(open);
        let next = tokens(c, "still */ return x;", &mut open);
        assert_eq!(kind_of(&next, "still"), Kind::Comment);
        assert_eq!(kind_of(&next, "return"), Kind::Keyword);
        assert_eq!(kind_of(&kinds("latex", r"\frac{a}{b} % c"), r"\frac"), Kind::Keyword);
    }

    /// Numbered lines: the numbers stand in a column of their own and are never taken for code.
    #[test]
    fn numbered_lines_keep_the_code_as_written() {
        let source = "x = 1\n\ny = x";
        let mut shape = code_shape("python", source, None, Some(9), 12.0, Xfrm::new(0.0, 0.0, 200.0, 50.0));
        let body = shape.text.clone().unwrap();
        let first: Vec<String> = body.paragraphs.iter().map(|p| p.runs[0].text.clone()).collect();
        assert_eq!(first.iter().map(|t| t.len()).collect::<std::collections::HashSet<_>>().len(), 1, "one column: {first:?}");
        assert!(first[0].trim() == "9" && first[2].trim() == "11");
        assert_eq!(source_of(&body), source, "the numbers are not code");
        rehighlight(&mut shape);
        assert_eq!(source_of(shape.text.as_ref().unwrap()), source, "and stay out of it when recoloured");
    }

    /// Steps `1|3`: line 1 stands out when the slide appears and line 3 at the click; the other
    /// lines are dimmed meanwhile, in the show's states (so the PDF and reveal.js follow).
    #[test]
    fn line_highlights_dim_the_other_lines_step_by_step() {
        let mut s = crate::Session::with_new();
        let id = s.execute("insert.code", &json!({"language": "python", "text": "a = 1\nb = 2\nc = a + b", "steps": "1|3"})).unwrap()["id"].clone();
        let id = deckcraft_model::ShapeId(serde_json::from_value(id).unwrap());
        let doc = s.doc().unwrap().doc.clone();
        let i = s.doc().unwrap().selection.slide;
        assert_eq!(deckcraft_render::show_steps(&doc, i), 1, "one click: to the second highlight");
        let opacity = |step: usize, line: usize| {
            let st = deckcraft_render::step_states(&doc, i, step)(id);
            st.paras.iter().find(|(p, _)| *p == line).map_or(1.0, |(_, p)| p.opacity)
        };
        assert!(opacity(0, 0) > 0.9 && opacity(0, 1) < 0.5 && opacity(0, 2) < 0.5, "line 1 first");
        assert!(opacity(1, 0) < 0.5 && opacity(1, 1) < 0.5 && opacity(1, 2) > 0.9, "then line 3");
    }

    /// The beamer export dims the same lines on the same pages.
    #[test]
    fn the_beamer_export_dims_code_lines_step_by_step() {
        let mut s = crate::Session::with_new();
        s.execute("insert.code", &json!({"language": "python", "text": "a = 1\nb = 2", "steps": "1|2"})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        let tex = super::super::texexport::beamer(&doc, "talk").tex;
        assert_eq!(tex.matches("\\setbeamercovered{transparent=70}").count(), 2, "each line dimmed on one step");
        assert!(tex.contains("\\uncover<1>{") && tex.contains("\\uncover<2->{") || tex.contains("\\uncover<2>{"), "{tex}");
    }

    /// Typing in a code box, then leaving it, colours what was typed.
    #[test]
    fn typed_code_is_coloured_on_leaving_the_box() {
        let mut s = crate::Session::with_new();
        s.execute("insert.code", &json!({"language": "python"})).unwrap();
        s.execute("text.insert", &json!({"text": "return 42"})).unwrap();
        s.execute("text.exit", &json!({})).unwrap();
        let st = s.doc().unwrap();
        let sh = st.current_slide().unwrap().shapes.iter().find(|sh| language_of(sh).is_some()).unwrap();
        let runs = &sh.text.as_ref().unwrap().paragraphs[0].runs;
        let colour = |piece: &str| runs.iter().find(|r| r.text.contains(piece)).and_then(|r| r.props.fill.clone());
        assert_ne!(colour("return"), colour("42"), "keyword and number apart: {runs:?}");
        s.execute("edit.undo", &json!({})).unwrap();
    }

    #[test]
    fn a_code_box_keeps_its_lines_and_recolours_them() {
        let source = "for i in range(3):\n    print(i)";
        let mut shape = code_shape("py", source, Some("1|2"), None, 12.0, Xfrm::new(0.0, 0.0, 200.0, 50.0));
        assert_eq!(language_of(&shape), Some("python"));
        let body = shape.text.clone().unwrap();
        assert_eq!(body.paragraphs.len(), 2, "a paragraph a line");
        assert_eq!(source_of(&body), source, "the code reads back as written");
        // Typing in the box leaves runs of one colour; leaving it colours them again.
        if let Some(b) = shape.text.as_mut() {
            b.paragraphs[1].runs =
                vec![Run { text: "    return i".into(), props: RunProps { size: Some(12.0), ..Default::default() }, kind: RunKind::Text }];
        }
        rehighlight(&mut shape);
        let line = &shape.text.as_ref().unwrap().paragraphs[1];
        assert!(line.runs.len() > 1, "recoloured: {line:?}");
        assert!(line.runs.iter().all(|r| r.props.font.as_deref() == Some(FONT) && r.props.size == Some(12.0)));
    }
}
