//! A beamer document read into frames of elements: paragraphs, lists, displayed equations, blocks,
//! columns, pictures, LaTeX kept as source, outlines and the title page, with their overlays. The
//! user's own macros are expanded in text (TeX expands them in mathematics, from the preamble).

use std::collections::HashMap;

use super::scan::{Scan, max_step, shows, strip_comments};

/// A user macro: `\newcommand{\name}[n][default]{body}` or `\def\name#1{body}`.
#[derive(Clone, Debug)]
pub(super) struct Macro {
    pub args: usize,
    pub default: Option<String>,
    pub body: String,
}

/// What the preamble says.
#[derive(Default, Debug)]
pub(super) struct Preamble {
    pub class: String,
    pub class_options: Vec<String>,
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub institute: String,
    pub date: String,
    pub macros: HashMap<String, Macro>,
    /// User environments: `\newenvironment{name}[n]{begin}{end}`: the begin code as a macro, and
    /// the end code.
    pub envs: HashMap<String, (Macro, String)>,
    /// textpos's units (`\TPHorizModule`, `\TPVertModule`) and origin, in points.
    pub tp_module: (f64, f64),
    pub tp_origin: (f64, f64),
    pub colors: HashMap<String, [u8; 3]>,
    /// Theorem-like environments: name → title (`\newtheorem{hyp}{Assumption}`).
    pub theorems: HashMap<String, String>,
    /// `\bibliography{a,b}` and `\addbibresource{c}` files, as written.
    pub bib: Vec<String>,
    /// The lines equations need: packages for mathematics, macros, operators, colours, font theme.
    pub tex: String,
}

/// An overlay on an element: `\pause` before it, its specification, whether it takes no room
/// while hidden (`\only`).
#[derive(Clone, Default, Debug, PartialEq)]
pub(super) struct Ov {
    pub pause: bool,
    pub spec: String,
    pub only: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// A piece of text in a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Inline {
    Text { text: String, bold: bool, italic: bool, color: Option<[u8; 3]>, alert: bool },
    Math(String),
    Cite { keys: Vec<String>, textual: bool },
    Footnote(String),
    Break,
}

#[derive(Clone, Debug)]
pub(super) struct Item {
    pub spec: String,
    pub body: Vec<Elem>,
}

#[derive(Clone, Debug)]
pub(super) enum Elem {
    Para {
        inl: Vec<Inline>,
        align: Align,
        ov: Ov,
    },
    List {
        numbered: bool,
        items: Vec<Item>,
        step: bool,
        ov: Ov,
    },
    Math {
        latex: String,
        numbered: bool,
        ov: Ov,
    },
    Block {
        kind: String,
        title: Vec<Inline>,
        body: Vec<Elem>,
        ov: Ov,
    },
    Columns(Vec<(f64, Vec<Elem>)>),
    /// A picture file; `width` a share of the line, `abs` a width in beamer points.
    Figure {
        path: String,
        width: Option<f64>,
        abs: Option<f64>,
        height: Option<f64>,
        align: Align,
        ov: Ov,
    },
    Raw {
        source: String,
        ov: Ov,
    },
    Toc {
        current: bool,
    },
    /// Placed by textpos: at (`x`, `y`), `w` wide, in beamer points from the page's top left.
    Placed {
        x: f64,
        y: f64,
        w: f64,
        body: Vec<Elem>,
    },
    Title,
    /// The reference list (`\printbibliography`, `\bibliography`, `thebibliography`).
    Bibliography,
    Pause,
}

impl Elem {
    pub fn ov_mut(&mut self) -> Option<&mut Ov> {
        match self {
            Elem::Para { ov, .. }
            | Elem::List { ov, .. }
            | Elem::Math { ov, .. }
            | Elem::Block { ov, .. }
            | Elem::Figure { ov, .. }
            | Elem::Raw { ov, .. } => Some(ov),
            Elem::Columns(_) | Elem::Toc { .. } | Elem::Placed { .. } | Elem::Title | Elem::Bibliography | Elem::Pause => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Frame {
    pub title: Vec<Inline>,
    pub subtitle: Vec<Inline>,
    /// The title set right or centred (`\begin{flushright}` in it).
    pub title_align: Align,
    pub elems: Vec<Elem>,
    pub notes: String,
}

#[derive(Clone, Debug)]
pub(super) enum Part {
    Section(String),
    Frame(Frame),
    Note(String),
}

/// The bibliography entries the text's `\citeauthor`, `\citetitle` and `\citeyear` read.
pub(super) type Bib = HashMap<String, deckcraft_model::bib::BibEntry>;

/// Parsing state: the preamble's macros and colours, what was met but not understood.
pub(super) struct Parser<'a> {
    pub pre: &'a Preamble,
    pub bib: &'a Bib,
    pub warnings: Vec<String>,
    /// The frame's last step: inline `\only` keeps the text shown on it.
    last_step: u32,
    budget: usize,
}

/// Packages whose commands equations may use.
const MATH_PACKAGES: &[&str] = &[
    "amsmath",
    "amssymb",
    "amsfonts",
    "mathrsfs",
    "dsfont",
    "bm",
    "mathtools",
    "stmaryrd",
    "esint",
    "bbm",
    "upgreek",
    "cancel",
    "xcolor",
    "color",
    "siunitx",
    "nicefrac",
    "mathdots",
    "amsthm",
];

/// The basic colours every LaTeX knows.
fn base_color(name: &str) -> Option<[u8; 3]> {
    Some(match name {
        "red" => [255, 0, 0],
        "green" => [0, 255, 0],
        "blue" => [0, 0, 255],
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        "gray" | "grey" => [128, 128, 128],
        "darkgray" => [64, 64, 64],
        "lightgray" => [191, 191, 191],
        "cyan" => [0, 255, 255],
        "magenta" => [255, 0, 255],
        "yellow" => [255, 255, 0],
        "orange" => [255, 128, 0],
        "purple" => [191, 0, 64],
        "brown" => [191, 128, 64],
        "olive" => [128, 128, 0],
        "teal" => [0, 128, 128],
        "violet" => [128, 0, 128],
        "pink" => [255, 191, 191],
        "lime" => [191, 255, 0],
        _ => return None,
    })
}

/// A colour as `\definecolor` gives it: `RGB` (0–255), `rgb` (0–1), `HTML`, `gray`, `cmyk`.
fn color_of(model: &str, spec: &str) -> Option<[u8; 3]> {
    let nums: Vec<f64> = spec.split(',').filter_map(|v| v.trim().parse::<f64>().ok()).collect();
    let k = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    match model.trim() {
        "RGB" if nums.len() == 3 => Some([nums[0].clamp(0.0, 255.0) as u8, nums[1].clamp(0.0, 255.0) as u8, nums[2].clamp(0.0, 255.0) as u8]),
        "rgb" if nums.len() == 3 => Some([k(nums[0]), k(nums[1]), k(nums[2])]),
        "gray" if nums.len() == 1 => Some([k(nums[0]); 3]),
        "cmyk" if nums.len() == 4 => {
            let w = 1.0 - nums[3];
            Some([k((1.0 - nums[0]) * w), k((1.0 - nums[1]) * w), k((1.0 - nums[2]) * w)])
        }
        "HTML" => {
            let h = spec.trim().trim_start_matches('#');
            let v = u32::from_str_radix(h, 16).ok()?;
            Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
        }
        _ => None,
    }
}

/// The preamble (everything before `\begin{document}`).
pub(super) fn preamble(src: &str) -> Preamble {
    let chars: Vec<char> = src.chars().collect();
    let mut s = Scan::new(&chars);
    let mut p = Preamble::default();
    let mut grid: Option<(f64, f64)> = None;
    while !s.eof() {
        if s.peek() != Some('\\') {
            s.i += 1;
            continue;
        }
        let start = s.i;
        let Some(name) = s.command() else { break };
        match name.as_str() {
            "documentclass" => {
                p.class_options = s.optional().unwrap_or_default().split(',').map(|o| o.trim().to_owned()).filter(|o| !o.is_empty()).collect();
                p.class = s.group().unwrap_or_default().trim().to_owned();
            }
            "usepackage" | "RequirePackage" => {
                s.optional();
                let names = s.group().unwrap_or_default();
                if names.split(',').any(|n| MATH_PACKAGES.contains(&n.trim())) {
                    p.tex.push_str(&s.since(start));
                    p.tex.push('\n');
                }
            }
            "usefonttheme" => {
                s.optional();
                s.group();
                p.tex.push_str(&s.since(start));
                p.tex.push('\n');
            }
            "title" | "subtitle" | "author" | "institute" | "date" => {
                s.optional();
                let v = s.group().unwrap_or_default();
                match name.as_str() {
                    "title" => p.title = v,
                    "subtitle" => p.subtitle = v,
                    "author" => p.author = v,
                    "institute" => p.institute = v,
                    _ => p.date = v,
                }
            }
            "newcommand" | "renewcommand" | "providecommand" | "newcommand*" | "renewcommand*" | "providecommand*" => {
                let Some(mname) = s.arg() else { continue };
                let args = s.optional().and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(0).min(9);
                let default = if args > 0 { s.optional() } else { None };
                let body = s.group().unwrap_or_default();
                let key = mname.trim().trim_start_matches('\\').to_owned();
                if name.starts_with("provide") && p.macros.contains_key(&key) {
                    continue;
                }
                p.macros.insert(key, Macro { args, default, body });
                p.tex.push_str(&s.since(start));
                p.tex.push('\n');
            }
            "def" | "gdef" | "edef" | "xdef" => {
                let Some(mname) = s.command() else { continue };
                let params_start = s.i;
                while s.peek().is_some_and(|c| c != '{') {
                    s.i += 1;
                }
                let params = s.since(params_start);
                let args = params.matches('#').count().min(9);
                let body = s.group().unwrap_or_default();
                p.macros.insert(mname, Macro { args, default: None, body });
                p.tex.push_str(&s.since(start));
                p.tex.push('\n');
            }
            "newenvironment" | "renewenvironment" | "newenvironment*" | "renewenvironment*" => {
                let ename = s.group().unwrap_or_default();
                let args = s.optional().and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(0).min(9);
                let default = if args > 0 { s.optional() } else { None };
                let begin = s.group().unwrap_or_default();
                let end = s.group().unwrap_or_default();
                p.envs.insert(ename.trim().to_owned(), (Macro { args, default, body: begin }, end));
            }
            "TPGrid" => {
                s.optional();
                let a = s.group().and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(16.0);
                let b = s.group().and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(16.0);
                grid = Some((a.max(1.0), b.max(1.0)));
            }
            "textblockorigin" => {
                let x = s.group().and_then(|v| length(&v).1).unwrap_or(0.0);
                let y = s.group().and_then(|v| length(&v).1).unwrap_or(0.0);
                p.tp_origin = (x, y);
            }
            "setlength" => {
                let what = s.group().unwrap_or_default();
                let value = s.group().unwrap_or_default();
                if let Some(v) = length(&value).1 {
                    match what.trim() {
                        "\\TPHorizModule" => p.tp_module.0 = v,
                        "\\TPVertModule" => p.tp_module.1 = v,
                        _ => {}
                    }
                }
            }
            "DeclareMathOperator" | "DeclareMathOperator*" => {
                s.group();
                s.group();
                p.tex.push_str(&s.since(start));
                p.tex.push('\n');
            }
            "definecolor" => {
                let cname = s.group().unwrap_or_default();
                let model = s.group().unwrap_or_default();
                let spec = s.group().unwrap_or_default();
                if let Some(c) = color_of(&model, &spec) {
                    p.colors.insert(cname.trim().to_owned(), c);
                }
                p.tex.push_str(&s.since(start));
                p.tex.push('\n');
            }
            "newtheorem" | "newtheorem*" => {
                let env = s.group().unwrap_or_default();
                s.optional();
                let title = s.group().unwrap_or_default();
                s.optional();
                p.theorems.insert(env.trim().to_owned(), title.trim().to_owned());
            }
            "bibliography" | "addbibresource" => {
                s.optional();
                for f in s.group().unwrap_or_default().split(',') {
                    let f = f.trim();
                    if !f.is_empty() {
                        p.bib.push(f.to_owned());
                    }
                }
            }
            _ => {}
        }
    }
    // textpos's default grid: the page in sixteenths, unless the modules were set.
    let (paper, _) = super::build::page(&p.class_options);
    let (gx, gy) = grid.unwrap_or((16.0, 16.0));
    if p.tp_module.0 <= 0.0 {
        p.tp_module.0 = paper.width / gx;
    }
    if p.tp_module.1 <= 0.0 {
        p.tp_module.1 = paper.height / gy;
    }
    p
}

/// Splits a whole document: its preamble, and the body between `\begin{document}` and
/// `\end{document}` (comments removed from both).
pub(super) fn split(src: &str) -> (String, String) {
    let clean = strip_comments(src);
    match clean.split_once("\\begin{document}") {
        Some((pre, rest)) => (pre.to_owned(), rest.split_once("\\end{document}").map_or(rest, |(b, _)| b).to_owned()),
        None => (clean.clone(), String::new()),
    }
}

/// A width as a share of the line (`0.59\textwidth` → 0.59), or in beamer points (`5cm`).
pub(super) fn length(spec: &str) -> (Option<f64>, Option<f64>) {
    let t = spec.trim();
    for unit in ["\\textwidth", "\\linewidth", "\\columnwidth", "\\hsize", "\\paperwidth"] {
        if let Some(n) = t.strip_suffix(unit) {
            let k = if n.trim().is_empty() { 1.0 } else { n.trim().parse::<f64>().unwrap_or(1.0) };
            return (Some(k), None);
        }
    }
    let units = [("cm", 72.0 / 2.54), ("mm", 72.0 / 25.4), ("in", 72.0), ("pt", 72.0 / 72.27), ("bp", 1.0), ("em", 11.0), ("ex", 5.0)];
    for (u, k) in units {
        if let Some(n) = t.strip_suffix(u)
            && let Ok(v) = n.trim().parse::<f64>()
        {
            return (None, Some(v * k));
        }
    }
    (None, None)
}

/// The mathematics TeX sets: [`math_overlays`], trimmed, with no blank line in it (a blank line
/// is a paragraph break, which mathematics may not hold).
fn math_source(latex: &str, last: u32) -> String {
    let m = math_overlays(latex, last);
    let mut out = String::with_capacity(m.len());
    for line in m.lines() {
        if line.trim().is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(line);
    }
    out.trim().to_owned()
}

/// Text in `\only`/`\uncover`… shown on step `last`, the rest of the source as it is; used for the
/// mathematics TeX sets (one state of the slide).
fn math_overlays(latex: &str, last: u32) -> String {
    let chars: Vec<char> = latex.chars().collect();
    let mut s = Scan::new(&chars);
    let mut out = String::new();
    while !s.eof() {
        let ch = s.c[s.i];
        if ch != '\\' {
            out.push(ch);
            s.i += 1;
            continue;
        }
        let start = s.i;
        let name = s.command().unwrap_or_default();
        match name.as_str() {
            "only" | "uncover" | "visible" | "onslide" | "invisible" => {
                let spec = s.angle().unwrap_or_default();
                // (`\onslide<2->` with nothing to apply to has no group.)
                if let Some(inner) = s.group()
                    && name != "invisible"
                    && (name != "only" || shows(&spec, last))
                {
                    out.push_str(&math_overlays(&inner, last));
                }
            }
            "label" => {
                s.group();
            }
            _ => out.push_str(&s.since(start)),
        }
    }
    out
}

/// Normalises a mathematics environment to what a displayed equation holds.
fn display_latex(env: &str, body: &str) -> String {
    let base = env.trim_end_matches('*');
    let body = body.trim();
    match base {
        "align" | "flalign" | "alignat" | "eqnarray" => format!("\\begin{{aligned}}{body}\\end{{aligned}}"),
        "gather" | "multline" => format!("\\begin{{gathered}}{body}\\end{{gathered}}"),
        _ => body.to_owned(),
    }
}

/// What a theorem-like environment shows: its block kind and title.
fn theorem_kind(env: &str, pre: &Preamble) -> Option<(String, String)> {
    let kinds = ["theorem", "lemma", "proposition", "corollary", "definition", "remark", "proof", "example"];
    if let Some(title) = pre.theorems.get(env) {
        let lower = title.to_lowercase();
        let kind = kinds.iter().find(|k| lower.starts_with(*k)).map_or("theorem", |k| k);
        return Some((if kind == "example" { "example".into() } else { kind.to_owned() }, title.clone()));
    }
    let base = env.trim_end_matches('*');
    if kinds.contains(&base) || matches!(base, "fact" | "problem" | "solution" | "definitions" | "examples") {
        let mut title: String = base.to_owned();
        if let Some(f) = title.get_mut(0..1) {
            f.make_ascii_uppercase();
        }
        let kind = match base {
            "fact" | "problem" | "solution" => "theorem",
            "definitions" => "definition",
            "examples" => "example",
            other => other,
        };
        return Some((kind.to_owned(), title));
    }
    None
}

impl<'a> Parser<'a> {
    pub fn new(pre: &'a Preamble, bib: &'a Bib) -> Self {
        Parser { pre, bib, warnings: Vec::new(), last_step: 1, budget: 2_000_000 }
    }

    fn warn(&mut self, w: String) {
        if !self.warnings.contains(&w) {
            self.warnings.push(w);
        }
    }

    /// The body: sections, frames and notes, in order.
    pub fn body(&mut self, body: &str) -> Vec<Part> {
        let chars: Vec<char> = body.chars().collect();
        let mut s = Scan::new(&chars);
        let mut parts = Vec::new();
        while !s.eof() {
            if s.peek() != Some('\\') {
                s.i += 1;
                continue;
            }
            let Some(name) = s.command() else { break };
            match name.as_str() {
                "section" | "section*" => {
                    s.optional();
                    parts.push(Part::Section(super::build::plain_text(&self.inline(&s.group().unwrap_or_default()))));
                }
                "frame" => {
                    s.angle();
                    let opts = s.optional().unwrap_or_default();
                    let inner = s.group().unwrap_or_default();
                    parts.push(Part::Frame(self.frame(&inner, &opts, None, None)));
                }
                "begin" => {
                    let env = s.group().unwrap_or_default();
                    if env == "frame" {
                        s.angle();
                        let opts = s.optional().unwrap_or_default();
                        // `\begin{frame}{Title}{Subtitle}`.
                        let save = s.i;
                        s.skip_inline_ws();
                        let (title, subtitle) = if s.peek() == Some('{') {
                            let t = s.group();
                            let save2 = s.i;
                            s.skip_inline_ws();
                            let st = if s.peek() == Some('{') { s.group() } else { None };
                            if st.is_none() {
                                s.i = save2;
                            }
                            (t, st)
                        } else {
                            s.i = save;
                            (None, None)
                        };
                        let inner = s.env_body("frame");
                        parts.push(Part::Frame(self.frame(&inner, &opts, title, subtitle)));
                    }
                }
                "note" => {
                    s.angle();
                    s.optional();
                    let text = s.group().unwrap_or_default();
                    parts.push(Part::Note(super::build::plain_text(&self.inline(&text))));
                }
                "maketitle" | "titlepage" => parts.push(Part::Frame(Frame { elems: vec![Elem::Title], ..Default::default() })),
                "subsection" | "subsection*" | "subsubsection" => {
                    s.optional();
                    s.group();
                }
                _ => {}
            }
        }
        parts
    }

    fn frame(&mut self, inner: &str, opts: &str, title: Option<String>, subtitle: Option<String>) -> Frame {
        let _ = opts;
        self.last_step = inner
            .match_indices('<')
            .filter_map(|(i, _)| inner.get(i + 1..).and_then(|r| r.split_once('>')).map(|(spec, _)| spec))
            .filter(|spec| spec.len() < 24 && !spec.contains('\n'))
            .map(max_step)
            .max()
            .unwrap_or(1)
            .max(1);
        let mut frame = Frame::default();
        if let Some(t) = title {
            frame.title = self.inline(&t);
        }
        if let Some(t) = subtitle {
            frame.subtitle = self.inline(&t);
        }
        frame.elems = self.elems(inner, Align::Left, &mut frame);
        frame
    }

    /// Block-level content.
    fn elems(&mut self, src: &str, align: Align, frame: &mut Frame) -> Vec<Elem> {
        let mut chars: Vec<char> = src.chars().collect();
        let mut out: Vec<Elem> = Vec::new();
        let mut para = String::new();
        let mut align = align;
        let mut i = 0usize;
        let flush = |p: &mut Parser, para: &mut String, out: &mut Vec<Elem>, align: Align| {
            if !para.trim().is_empty() {
                let inl = p.inline(para);
                if !inl.is_empty() {
                    out.push(Elem::Para { inl, align, ov: Ov::default() });
                }
            }
            para.clear();
        };
        while i < chars.len() {
            let c = chars[i];
            // A blank line ends the paragraph.
            if c == '\n' {
                let mut k = i + 1;
                while k < chars.len() && chars[k] != '\n' && chars[k].is_whitespace() {
                    k += 1;
                }
                if k < chars.len() && chars[k] == '\n' {
                    flush(self, &mut para, &mut out, align);
                    i = k + 1;
                    continue;
                }
                para.push(' ');
                i += 1;
                continue;
            }
            if c == '$' && chars.get(i + 1) == Some(&'$') {
                let mut s = Scan::new(&chars);
                s.i = i + 2;
                let start = s.i;
                while !s.eof() && !s.starts_with("$$") {
                    s.i += if s.peek() == Some('\\') { 2 } else { 1 };
                }
                let latex = s.since(start);
                flush(self, &mut para, &mut out, align);
                out.push(Elem::Math { latex: math_source(&latex, self.last_step), numbered: false, ov: Ov::default() });
                i = (s.i + 2).min(chars.len());
                continue;
            }
            // Inline mathematics goes to the paragraph as it is: TeX expands its macros.
            if let Some(end) = inline_math_end(&chars, i) {
                para.extend(&chars[i..end]);
                i = end;
                continue;
            }
            if c != '\\' {
                para.push(c);
                i += 1;
                continue;
            }
            let mut s = Scan::new(&chars);
            s.i = i;
            let start = i;
            let name = s.command().unwrap_or_default();
            match name.as_str() {
                "[" => {
                    let begin = s.i;
                    while !s.eof() && !s.starts_with("\\]") {
                        s.i += if s.peek() == Some('\\') { 2 } else { 1 };
                    }
                    let latex = s.since(begin);
                    s.i = (s.i + 2).min(chars.len());
                    flush(self, &mut para, &mut out, align);
                    out.push(Elem::Math { latex: math_source(&latex, self.last_step), numbered: false, ov: Ov::default() });
                }
                "begin" => {
                    let env = s.group().unwrap_or_default();
                    flush(self, &mut para, &mut out, align);
                    let mut made = self.environment(&env, &mut s, align, frame);
                    out.append(&mut made);
                }
                "frametitle" => {
                    s.angle();
                    s.optional();
                    let raw = s.group().unwrap_or_default();
                    frame.title_align = if raw.contains("\\begin{flushright}") || raw.contains("\\raggedleft") {
                        Align::Right
                    } else if raw.contains("\\begin{center}") || raw.contains("\\centering") {
                        Align::Center
                    } else {
                        Align::Left
                    };
                    frame.title = self.inline(&raw);
                }
                "framesubtitle" => {
                    s.angle();
                    frame.subtitle = self.inline(&s.group().unwrap_or_default());
                }
                "pause" => {
                    s.optional();
                    flush(self, &mut para, &mut out, align);
                    out.push(Elem::Pause);
                }
                "titlepage" | "maketitle" => {
                    flush(self, &mut para, &mut out, align);
                    out.push(Elem::Title);
                }
                "printbibliography" | "bibliography" => {
                    s.optional();
                    if name == "bibliography" {
                        s.group();
                    }
                    flush(self, &mut para, &mut out, align);
                    out.push(Elem::Bibliography);
                }
                "tableofcontents" => {
                    let opts = s.optional().unwrap_or_default();
                    flush(self, &mut para, &mut out, align);
                    out.push(Elem::Toc { current: opts.contains("currentsection") || opts.contains("currentsubsection") });
                }
                "includegraphics" => {
                    s.angle();
                    let opts = s.optional().unwrap_or_default();
                    let path = s.group().unwrap_or_default();
                    flush(self, &mut para, &mut out, align);
                    out.push(figure(&path, &opts, align));
                }
                "only" | "uncover" | "visible" | "onslide" | "alt" => {
                    let spec = s.angle().unwrap_or_default();
                    let Some(inner) = s.group() else {
                        // `\onslide<2->` alone: what follows shows from then on.
                        if !spec.is_empty() {
                            flush(self, &mut para, &mut out, align);
                            out.push(Elem::Pause);
                        }
                        i = s.i;
                        continue;
                    };
                    let block_level =
                        ["\\begin", "\\includegraphics", "\\[", "\\item", "$$"].iter().any(|k| inner.contains(k)) || inner.contains("\n\n");
                    if block_level {
                        flush(self, &mut para, &mut out, align);
                        let mut made = self.elems(&inner, align, frame);
                        for e in &mut made {
                            if let Some(ov) = e.ov_mut() {
                                if ov.spec.is_empty() {
                                    ov.spec = spec.clone();
                                }
                                ov.only |= name == "only";
                            }
                        }
                        out.append(&mut made);
                        if name == "alt" {
                            s.group();
                        }
                    } else {
                        // In the line: the text the slide's last step shows.
                        let keep = name != "only" || shows(&spec, self.last_step);
                        if keep {
                            para.push_str(&inner);
                        } else if name == "alt"
                            && let Some(other) = s.group()
                        {
                            para.push_str(&other);
                        }
                    }
                }
                "note" => {
                    s.angle();
                    s.optional();
                    let text = s.group().unwrap_or_default();
                    let plain = super::build::plain_text(&self.inline(&text));
                    if !frame.notes.is_empty() {
                        frame.notes.push('\n');
                    }
                    frame.notes.push_str(&plain);
                }
                "centering" => align = Align::Center,
                "raggedleft" => align = Align::Right,
                "raggedright" => align = Align::Left,
                "vspace" | "vspace*" | "hspace" | "hspace*" => {
                    s.group();
                    if para.trim().is_empty() {
                        para.clear();
                    } else {
                        para.push(' ');
                    }
                }
                "vfill" | "bigskip" | "medskip" | "smallskip" | "newpage" | "clearpage" | "noindent" | "par" => {
                    if name == "par" {
                        flush(self, &mut para, &mut out, align);
                    }
                }
                "label" => {
                    s.group();
                }
                "tiny" | "scriptsize" | "footnotesize" | "small" | "normalsize" | "large" | "Large" | "LARGE" | "huge" | "Huge" => {}
                n if self.pre.macros.contains_key(n) && self.budget > 0 => {
                    // Expand the user's macro in place and read on.
                    let exp = self.expand(n, &mut s);
                    let tail: Vec<char> = chars[s.i..].to_vec();
                    chars.truncate(start);
                    chars.extend(exp.chars());
                    chars.extend(tail);
                    i = start;
                    continue;
                }
                _ => {
                    // Text-level: the paragraph reads it.
                    para.push_str(&s.since(start));
                    i = s.i;
                    continue;
                }
            }
            i = s.i;
        }
        flush(self, &mut para, &mut out, align);
        out
    }

    fn environment(&mut self, env: &str, s: &mut Scan, align: Align, frame: &mut Frame) -> Vec<Elem> {
        let base = env.trim_end_matches('*');
        match base {
            "itemize" | "enumerate" | "description" => {
                let opt = s.optional().unwrap_or_default();
                let body = s.env_body(env);
                let step = opt.contains("<+") || opt.contains("<.");
                vec![Elem::List { numbered: base == "enumerate", items: self.items(&body, frame), step, ov: Ov::default() }]
            }
            "equation" | "align" | "gather" | "multline" | "eqnarray" | "displaymath" | "flalign" | "alignat" | "math" => {
                if base == "alignat" {
                    s.group();
                }
                let body = s.env_body(env);
                let numbered = !env.ends_with('*') && base != "displaymath" && base != "math";
                vec![Elem::Math { latex: math_source(&display_latex(env, &body), self.last_step), numbered, ov: Ov::default() }]
            }
            "block" | "alertblock" | "exampleblock" => {
                let spec = s.angle().unwrap_or_default();
                let title = s.group().unwrap_or_default();
                let body = s.env_body(env);
                let kind = match base {
                    "alertblock" => "alert",
                    "exampleblock" => "example",
                    _ => "block",
                };
                let ov = Ov { spec, ..Default::default() };
                vec![Elem::Block { kind: kind.into(), title: self.inline(&title), body: self.elems(&body, Align::Left, frame), ov }]
            }
            "columns" => {
                s.optional();
                let body = s.env_body(env);
                vec![self.columns(&body, frame)]
            }
            "column" => {
                // A column outside `columns`: its content.
                s.optional();
                s.group();
                let body = s.env_body(env);
                self.elems(&body, align, frame)
            }
            "center" => {
                let body = s.env_body(env);
                self.elems(&body, Align::Center, frame)
            }
            "flushright" => {
                let body = s.env_body(env);
                self.elems(&body, Align::Right, frame)
            }
            "flushleft" => {
                let body = s.env_body(env);
                self.elems(&body, Align::Left, frame)
            }
            "textblock" => {
                // textpos: `{width}(x,y)`, in its modules (`textblock`) or as lengths (`textblock*`).
                let star = env.ends_with('*');
                let wspec = s.group().unwrap_or_default();
                let at = s.paren().unwrap_or_default();
                let (mx, my) = self.pre.tp_module;
                let len =
                    |v: &str, module: f64| -> f64 { if star { length(v).1.unwrap_or(0.0) } else { v.trim().parse::<f64>().unwrap_or(0.0) * module } };
                let (ax, ay) = at.split_once(',').unwrap_or((&at, "0"));
                let (x, y) = (len(ax, mx) + self.pre.tp_origin.0, len(ay, my) + self.pre.tp_origin.1);
                let w = if star { length(&wspec).1.unwrap_or(200.0) } else { wspec.trim().parse::<f64>().unwrap_or(5.0) * mx };
                let body = s.env_body(env);
                vec![Elem::Placed { x, y, w, body: self.elems(&body, align, frame) }]
            }
            "overlayarea" | "overprint" | "minipage" | "figure" | "frame" | "actionenv" => {
                if matches!(base, "minipage") {
                    // `[position][height][inner position]{width}`.
                    while s.optional().is_some() {}
                    s.group();
                } else if base == "overlayarea" {
                    s.group();
                    s.group();
                } else if base == "figure" {
                    s.optional();
                }
                let body = s.env_body(env);
                let body = body.replace("\\caption", "\\par\\captiontext");
                self.elems(&body, align, frame)
            }
            "thebibliography" => {
                s.group();
                s.env_body(env);
                vec![Elem::Bibliography]
            }
            "onlyenv" | "uncoverenv" | "visibleenv" => {
                let spec = s.angle().unwrap_or_default();
                let body = s.env_body(env);
                let mut made = self.elems(&body, align, frame);
                for e in &mut made {
                    if let Some(ov) = e.ov_mut() {
                        if ov.spec.is_empty() {
                            ov.spec = spec.clone();
                        }
                        ov.only |= base == "onlyenv";
                    }
                }
                made
            }
            _ if self.pre.envs.contains_key(env) && self.budget > 0 => {
                // A user environment: its begin code, the body, its end code.
                let Some((m, end)) = self.pre.envs.get(env).cloned() else { return Vec::new() };
                let mut args = Vec::new();
                for n in 0..m.args {
                    match (n, &m.default) {
                        (0, Some(d)) => args.push(s.optional().unwrap_or_else(|| d.clone())),
                        _ => args.push(s.arg().unwrap_or_default()),
                    }
                }
                let mut begin = m.body.clone();
                for (n, a) in args.iter().enumerate().rev() {
                    begin = begin.replace(&format!("#{}", n + 1), a);
                }
                let body = s.env_body(env);
                let whole = format!("{begin}{body}{end}");
                self.budget = self.budget.saturating_sub(whole.len());
                self.elems(&whole, align, frame)
            }
            _ => {
                if let Some((kind, title)) = theorem_kind(base, self.pre) {
                    let spec = s.angle().unwrap_or_default();
                    let name = s.optional();
                    let body = s.env_body(env);
                    let mut t = title;
                    if let Some(n) = name {
                        t = format!("{t} ({})", super::build::plain_text(&self.inline(&n)));
                    }
                    return vec![Elem::Block {
                        kind,
                        title: vec![plain(&t)],
                        body: self.elems(&body, Align::Left, frame),
                        ov: Ov { spec, ..Default::default() },
                    }];
                }
                // Anything else stays LaTeX, typeset by TeX in a LaTeX box.
                let args_start = s.i;
                let body = s.env_body(env);
                let _ = args_start;
                if !matches!(base, "tabular" | "tabularx" | "tikzpicture" | "array" | "table" | "pgfpicture" | "verbatim") {
                    self.warn(format!("`{env}` is kept as LaTeX source (a LaTeX box)"));
                }
                vec![Elem::Raw { source: format!("\\begin{{{env}}}{body}\\end{{{env}}}"), ov: Ov::default() }]
            }
        }
    }

    fn items(&mut self, body: &str, frame: &mut Frame) -> Vec<Item> {
        // `\only<2>{\item …}` is an item shown on step 2.
        let body = items_under_overlays(body);
        // Split at `\item` at depth 0 (not inside groups or nested environments).
        let chars: Vec<char> = body.chars().collect();
        let mut starts = Vec::new();
        let (mut depth, mut env) = (0i32, 0i32);
        let mut k = 0;
        while k < chars.len() {
            match chars[k] {
                '\\' => {
                    let rest: String = chars[k..chars.len().min(k + 7)].iter().collect();
                    if rest.starts_with("\\begin{") {
                        env += 1;
                    } else if rest.starts_with("\\end{") {
                        env -= 1;
                    } else if depth == 0 && env == 0 && rest.starts_with("\\item") && !chars.get(k + 5).is_some_and(|c| c.is_ascii_alphabetic()) {
                        starts.push(k);
                    }
                    k += 2;
                    continue;
                }
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            k += 1;
        }
        let mut items = Vec::new();
        for (n, &at) in starts.iter().enumerate() {
            let end = starts.get(n + 1).copied().unwrap_or(chars.len());
            let mut s = Scan::new(&chars[..end]);
            s.i = at + 5;
            let spec = s.angle().unwrap_or_default();
            let label = s.optional();
            let mut text: String = chars[s.i.min(end)..end].iter().collect();
            if let Some(l) = label {
                text = format!("\\textbf{{{l}}} {text}");
            }
            items.push(Item { spec, body: self.elems(&text, Align::Left, frame) });
        }
        items
    }

    fn columns(&mut self, body: &str, frame: &mut Frame) -> Elem {
        let chars: Vec<char> = body.chars().collect();
        let mut s = Scan::new(&chars);
        let mut cols = Vec::new();
        while !s.eof() {
            if s.starts_with("\\begin{column}") {
                s.i += "\\begin{column}".chars().count();
                s.optional();
                let w = s.group().unwrap_or_default();
                let inner = s.env_body("column");
                let (share, abs) = length(&w);
                let share = share.or(abs.map(|a| a / 340.0)).unwrap_or(0.5);
                cols.push((share, self.elems(&inner, Align::Left, frame)));
                continue;
            }
            s.i += 1;
        }
        Elem::Columns(cols)
    }

    /// Expands user macro `name` (the cursor after its name): its body with the arguments put in.
    fn expand(&mut self, name: &str, s: &mut Scan) -> String {
        let Some(m) = self.pre.macros.get(name).cloned() else { return String::new() };
        self.budget = self.budget.saturating_sub(1 + m.body.len());
        let mut args: Vec<String> = Vec::new();
        for n in 0..m.args {
            if n == 0
                && let Some(d) = &m.default
            {
                args.push(s.optional().unwrap_or_else(|| d.clone()));
                continue;
            }
            args.push(s.arg().unwrap_or_default());
        }
        let mut out = m.body.clone();
        for (n, a) in args.iter().enumerate().rev() {
            out = out.replace(&format!("#{}", n + 1), a);
        }
        // What it grows the text by counts too: a macro that feeds itself stops, not the memory.
        if out.len() > self.budget {
            self.budget = 0;
            return String::new();
        }
        self.budget -= out.len();
        out
    }

    /// Text-level content: runs of styled text, inline mathematics, citations, footnotes, breaks.
    pub fn inline(&mut self, src: &str) -> Vec<Inline> {
        let mut out = Vec::new();
        self.inline_into(src, Style::default(), &mut out);
        // Collapse spaces; trim the ends.
        let mut merged: Vec<Inline> = Vec::new();
        for item in out {
            match (merged.last_mut(), item) {
                (Some(Inline::Text { text, bold, italic, color, alert }), Inline::Text { text: t2, bold: b2, italic: i2, color: c2, alert: a2 })
                    if *bold == b2 && *italic == i2 && *color == c2 && *alert == a2 =>
                {
                    text.push_str(&t2)
                }
                (_, item) => merged.push(item),
            }
        }
        for item in &mut merged {
            if let Inline::Text { text, .. } = item {
                let mut collapsed = String::with_capacity(text.len());
                let mut prev_space = false;
                for c in text.chars() {
                    let space = c == ' ' || c == '\n' || c == '\t';
                    if space {
                        if !prev_space {
                            collapsed.push(' ');
                        }
                    } else {
                        collapsed.push(c);
                    }
                    prev_space = space;
                }
                *text = collapsed;
            }
        }
        if let Some(Inline::Text { text, .. }) = merged.first_mut() {
            *text = text.trim_start().to_owned();
        }
        if let Some(Inline::Text { text, .. }) = merged.last_mut() {
            *text = text.trim_end().to_owned();
        }
        merged.retain(|i| !matches!(i, Inline::Text { text, .. } if text.is_empty()));
        merged
    }

    fn inline_into(&mut self, src: &str, style: Style, out: &mut Vec<Inline>) {
        let mut chars: Vec<char> = src.chars().collect();
        let mut style = style;
        let mut i = 0usize;
        let text = |out: &mut Vec<Inline>, st: &Style, t: &str| {
            out.push(Inline::Text { text: t.to_owned(), bold: st.bold, italic: st.italic, color: st.color, alert: st.alert });
        };
        while i < chars.len() {
            let c = chars[i];
            match c {
                '{' => {
                    let mut s = Scan::new(&chars);
                    s.i = i;
                    let inner = s.group().unwrap_or_default();
                    self.inline_into(&inner, style.clone(), out);
                    i = s.i;
                    continue;
                }
                '}' => {
                    i += 1;
                    continue;
                }
                '$' => {
                    let mut k = i + 1;
                    while k < chars.len() && chars[k] != '$' {
                        k += if chars[k] == '\\' { 2 } else { 1 };
                    }
                    let latex: String = chars[i + 1..k.min(chars.len())].iter().collect();
                    out.push(Inline::Math(math_source(&latex, self.last_step)));
                    i = (k + 1).min(chars.len());
                    continue;
                }
                '~' => {
                    text(out, &style, "\u{a0}");
                    i += 1;
                    continue;
                }
                '`' | '\'' | '-' => {
                    let rest: String = chars[i..chars.len().min(i + 3)].iter().collect();
                    let (t, n) = if rest.starts_with("---") {
                        ("—", 3)
                    } else if rest.starts_with("--") {
                        ("–", 2)
                    } else if rest.starts_with("``") {
                        ("“", 2)
                    } else if rest.starts_with("''") {
                        ("”", 2)
                    } else if c == '`' {
                        ("‘", 1)
                    } else if c == '\'' {
                        ("’", 1)
                    } else {
                        ("-", 1)
                    };
                    text(out, &style, t);
                    i += n;
                    continue;
                }
                '\\' => {}
                _ => {
                    text(out, &style, &c.to_string());
                    i += 1;
                    continue;
                }
            }
            let mut s = Scan::new(&chars);
            s.i = i;
            let start = i;
            let name = s.command().unwrap_or_default();
            match name.as_str() {
                "(" => {
                    let begin = s.i;
                    while !s.eof() && !s.starts_with("\\)") {
                        s.i += if s.peek() == Some('\\') { 2 } else { 1 };
                    }
                    out.push(Inline::Math(math_source(&s.since(begin), self.last_step)));
                    s.i = (s.i + 2).min(chars.len());
                }
                "\\" | "newline" | "linebreak" | "cr" => {
                    s.optional();
                    out.push(Inline::Break);
                }
                "textbf" | "textit" | "emph" | "textsl" | "alert" | "structure" | "textnormal" | "textrm" | "textsf" | "texttt" | "textsc"
                | "textup" | "textmd" | "mbox" | "hbox" | "text" | "underline" | "uline" | "captiontext" => {
                    s.angle();
                    let inner = s.group().unwrap_or_default();
                    let mut st = style.clone();
                    match name.as_str() {
                        "textbf" => st.bold = true,
                        "textit" | "textsl" => st.italic = true,
                        "emph" => st.italic = !st.italic,
                        "alert" => st.alert = true,
                        "textnormal" | "textrm" | "textup" | "textmd" => {
                            st.bold = false;
                            st.italic = false;
                        }
                        "structure" => st.color = Some([31, 64, 122]),
                        _ => {}
                    }
                    self.inline_into(&inner, st, out);
                }
                "bf" | "bfseries" => style.bold = true,
                "it" | "itshape" | "em" | "sl" | "slshape" => style.italic = true,
                "rm" | "normalfont" | "upshape" | "mdseries" | "sf" | "tt" | "sffamily" | "rmfamily" | "ttfamily" => {
                    if matches!(name.as_str(), "normalfont" | "upshape") {
                        style.italic = false;
                    }
                    if matches!(name.as_str(), "normalfont" | "mdseries") {
                        style.bold = false;
                    }
                }
                "textcolor" | "color" => self.inline_color(&name, &mut s, &mut style, out),
                "cite" | "citep" | "citet" | "parencite" | "textcite" | "autocite" | "footcite" | "Cite" | "Parencite" | "Textcite" => {
                    s.optional();
                    s.optional();
                    let keys: Vec<String> = s.group().unwrap_or_default().split(',').map(|k| k.trim().to_owned()).filter(|k| !k.is_empty()).collect();
                    let textual = matches!(name.as_str(), "citet" | "textcite" | "Textcite");
                    out.push(Inline::Cite { keys, textual });
                }
                "citeauthor" | "Citeauthor" | "citetitle" | "citeyear" | "citeyearpar" => {
                    s.optional();
                    let key = s.group().unwrap_or_default();
                    let t = self.cite_field(&name, key.trim());
                    text(out, &style, &t);
                }
                "footnote" => {
                    s.angle();
                    s.optional();
                    out.push(Inline::Footnote(s.group().unwrap_or_default()));
                }
                "only" | "uncover" | "visible" | "onslide" | "invisible" => {
                    let spec = s.angle().unwrap_or_default();
                    if let Some(inner) = s.group()
                        && name != "invisible"
                        && (name != "only" || shows(&spec, self.last_step))
                    {
                        self.inline_into(&inner, style.clone(), out);
                    }
                }
                "alt" => {
                    let spec = s.angle().unwrap_or_default();
                    let a = s.group().unwrap_or_default();
                    let b = s.group().unwrap_or_default();
                    self.inline_into(if shows(&spec, self.last_step) { &a } else { &b }, style.clone(), out);
                }
                "href" => {
                    s.group();
                    let inner = s.group().unwrap_or_default();
                    self.inline_into(&inner, style.clone(), out);
                }
                "url" | "nolinkurl" => text(out, &style, &s.group().unwrap_or_default()),
                "begin" => self.inline_env(&mut s, &style, out),
                "end" => {
                    s.group();
                }
                "includegraphics" => {
                    s.angle();
                    s.optional();
                    s.group();
                    self.warn("a picture inside a line of text (a logo in a title?) is left out".into());
                }
                "hline" | "toprule" | "midrule" | "bottomrule" | "cline" | "cmidrule" => {
                    if matches!(name.as_str(), "cline" | "cmidrule") {
                        s.group();
                    }
                }
                "ref" | "eqref" | "pageref" | "autoref" => {
                    let key = s.group().unwrap_or_default();
                    let _ = key;
                    text(out, &style, "??");
                }
                "label" | "vspace" | "vspace*" | "hspace" | "hspace*" | "phantom" | "hphantom" | "vphantom" | "index" | "rule" => {
                    s.optional();
                    s.group();
                    if name == "rule" {
                        s.group();
                    }
                    if name.starts_with("hspace") {
                        text(out, &style, " ");
                    }
                }
                "," | ";" | ":" | " " | "quad" | "qquad" | "enspace" | "thinspace" | "hfill" | "hfil" | "space" => text(out, &style, " "),
                "!" | "/" | "-" | "@" | "relax" | "noindent" | "centering" | "ignorespaces" | "protect" | "displaystyle" | "par" => {}
                "&" | "%" | "$" | "#" | "_" | "{" | "}" => text(out, &style, &name),
                "ldots" | "dots" | "textellipsis" => text(out, &style, "…"),
                "LaTeX" => text(out, &style, "LaTeX"),
                "TeX" => text(out, &style, "TeX"),
                "textbackslash" => text(out, &style, "\\"),
                "textasciitilde" => text(out, &style, "~"),
                "textbullet" => text(out, &style, "•"),
                "S" => text(out, &style, "§"),
                "ss" => text(out, &style, "ß"),
                "o" => text(out, &style, "ø"),
                "O" => text(out, &style, "Ø"),
                "ae" => text(out, &style, "æ"),
                "today" => text(out, &style, &chrono::Local::now().format("%B %-d, %Y").to_string()),
                "'" | "`" | "^" | "\"" | "~" | "c" | "=" | "." | "v" | "u" | "H" | "r" => {
                    let base = s.arg().unwrap_or_default();
                    text(out, &style, &accent(&name, &base));
                }
                "tiny" | "scriptsize" | "footnotesize" | "small" | "normalsize" | "large" | "Large" | "LARGE" | "huge" | "Huge" => {}
                n if self.pre.macros.contains_key(n) && self.budget > 0 => {
                    let exp = self.expand(n, &mut s);
                    let tail: Vec<char> = chars[s.i..].to_vec();
                    chars.truncate(start);
                    chars.extend(exp.chars());
                    chars.extend(tail);
                    i = start;
                    continue;
                }
                other => {
                    // An unknown command: its argument's text, if it has one.
                    if !other.is_empty() && other.chars().all(|c| c.is_ascii_alphabetic()) {
                        self.warn(format!("`\\{other}` is not understood: its text is kept"));
                    }
                    s.angle();
                    s.optional();
                    if let Some(inner) = s.group() {
                        self.inline_into(&inner, style.clone(), out);
                    }
                }
            }
            i = s.i;
        }
    }

    /// An environment in a line (a title's `flushright` or `tabular`): its text, its arguments gone.
    fn inline_env(&mut self, s: &mut Scan, style: &Style, out: &mut Vec<Inline>) {
        let env = s.group().unwrap_or_default();
        match env.trim_end_matches('*') {
            "tabular" | "array" => {
                s.optional();
                s.group();
            }
            "tabularx" => {
                s.group();
                s.group();
            }
            "minipage" => {
                while s.optional().is_some() {}
                s.group();
            }
            _ => {
                s.optional();
            }
        }
        let inner = s.env_body(&env);
        self.inline_into(&inner, style.clone(), out);
    }

    /// `\textcolor[model]{colour}{text}` (its text in the colour) or `\color{colour}` (what
    /// follows in the group, by changing `style`).
    fn inline_color(&mut self, name: &str, s: &mut Scan, style: &mut Style, out: &mut Vec<Inline>) {
        s.angle();
        let model = s.optional();
        let spec = s.group().unwrap_or_default();
        let color = match model {
            Some(m) => color_of(&m, &spec),
            None => self.named_color(&spec),
        };
        if name == "textcolor" {
            let inner = s.group().unwrap_or_default();
            let mut st = style.clone();
            st.color = color.or(st.color);
            self.inline_into(&inner, st, out);
        } else {
            style.color = color.or(style.color);
        }
    }

    fn named_color(&self, spec: &str) -> Option<[u8; 3]> {
        // `name`, `name!40` (with white), `name!40!other`.
        let mut parts = spec.split('!');
        let first = parts.next()?.trim();
        let base = self.pre.colors.get(first).copied().or_else(|| base_color(first))?;
        let Some(pct) = parts.next().and_then(|p| p.trim().parse::<f64>().ok()) else { return Some(base) };
        let other = parts.next().map(str::trim).and_then(|o| self.pre.colors.get(o).copied().or_else(|| base_color(o))).unwrap_or([255, 255, 255]);
        let k = (pct / 100.0).clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| (f64::from(a) * k + f64::from(b) * (1.0 - k)).round() as u8;
        Some([mix(base[0], other[0]), mix(base[1], other[1]), mix(base[2], other[2])])
    }

    fn cite_field(&self, cmd: &str, key: &str) -> String {
        let Some(e) = self.bib.get(key) else { return key.to_owned() };
        match cmd {
            "citeauthor" | "Citeauthor" => deckcraft_model::bib::short_authors(e),
            "citetitle" => deckcraft_model::bib::plain(e.field("title").unwrap_or(key)),
            _ => deckcraft_model::bib::year(e),
        }
    }
}

#[derive(Clone, Default)]
struct Style {
    bold: bool,
    italic: bool,
    color: Option<[u8; 3]>,
    alert: bool,
}

/// Where the inline mathematics starting at `i` (`$…$` or `\(…\)`) ends; `None` when none starts there.
fn inline_math_end(chars: &[char], i: usize) -> Option<usize> {
    match (chars.get(i), chars.get(i + 1)) {
        (Some('$'), next) if next != Some(&'$') => {
            let mut k = i + 1;
            while k < chars.len() && chars[k] != '$' {
                k += if chars[k] == '\\' { 2 } else { 1 };
            }
            Some((k + 1).min(chars.len()))
        }
        (Some('\\'), Some('(')) => {
            let mut k = i + 2;
            while k + 1 < chars.len() && !(chars[k] == '\\' && chars[k + 1] == ')') {
                k += if chars[k] == '\\' { 2 } else { 1 };
            }
            Some((k + 2).min(chars.len()))
        }
        _ => None,
    }
}

/// `\only<s>{\item A \item B}` (or `\uncover`, `\visible`, `\onslide`) as `\item<s> A \item<s> B`.
fn items_under_overlays(body: &str) -> String {
    let chars: Vec<char> = body.chars().collect();
    let mut s = Scan::new(&chars);
    let mut out = String::new();
    while !s.eof() {
        if s.peek() != Some('\\') {
            out.push(s.c[s.i]);
            s.i += 1;
            continue;
        }
        let start = s.i;
        let name = s.command().unwrap_or_default();
        if matches!(name.as_str(), "only" | "uncover" | "visible" | "onslide") {
            let save = s.i;
            if let Some(spec) = s.angle()
                && let Some(inner) = s.group()
                && inner.trim_start().starts_with("\\item")
            {
                out.push_str(&inner.replace("\\item ", &format!("\\item<{spec}> ")).replace("\\item\n", &format!("\\item<{spec}>\n")));
                continue;
            }
            s.i = save;
        }
        out.push_str(&s.since(start));
    }
    out
}

fn plain(t: &str) -> Inline {
    Inline::Text { text: t.to_owned(), bold: false, italic: false, color: None, alert: false }
}

fn figure(path: &str, opts: &str, align: Align) -> Elem {
    let mut width = None;
    let mut abs = None;
    let mut height = None;
    for opt in opts.split(',') {
        let Some((k, v)) = opt.split_once('=') else { continue };
        match k.trim() {
            "width" => (width, abs) = length(v),
            "height" => height = length(v).1,
            "scale" => {
                if let Ok(s) = v.trim().parse::<f64>() {
                    width = Some(-s);
                }
            }
            _ => {}
        }
    }
    Elem::Figure { path: path.trim().to_owned(), width, abs, height, align, ov: Ov::default() }
}

/// A letter with an accent command: `\'e` → é.
fn accent(cmd: &str, base: &str) -> String {
    let b = base.trim();
    let mark = match cmd {
        "'" => '\u{301}',
        "`" => '\u{300}',
        "^" => '\u{302}',
        "\"" => '\u{308}',
        "~" => '\u{303}',
        "c" => '\u{327}',
        "=" => '\u{304}',
        "." => '\u{307}',
        "v" => '\u{30c}',
        "u" => '\u{306}',
        "H" => '\u{30b}',
        "r" => '\u{30a}',
        _ => return b.to_owned(),
    };
    let b = if b == "\\i" { "ı" } else { b };
    let composed: String = format!("{b}{mark}");
    // Prefer the precomposed letter for the common ones.
    let table = [
        ("e\u{301}", "é"),
        ("e\u{300}", "è"),
        ("e\u{302}", "ê"),
        ("e\u{308}", "ë"),
        ("a\u{300}", "à"),
        ("a\u{302}", "â"),
        ("a\u{308}", "ä"),
        ("a\u{301}", "á"),
        ("i\u{302}", "î"),
        ("ı\u{302}", "î"),
        ("i\u{308}", "ï"),
        ("ı\u{308}", "ï"),
        ("i\u{301}", "í"),
        ("ı\u{301}", "í"),
        ("o\u{302}", "ô"),
        ("o\u{308}", "ö"),
        ("o\u{301}", "ó"),
        ("u\u{308}", "ü"),
        ("u\u{300}", "ù"),
        ("u\u{302}", "û"),
        ("u\u{301}", "ú"),
        ("c\u{327}", "ç"),
        ("n\u{303}", "ñ"),
        ("E\u{301}", "É"),
        ("A\u{308}", "Ä"),
        ("O\u{308}", "Ö"),
        ("U\u{308}", "Ü"),
        ("C\u{327}", "Ç"),
    ];
    table.iter().find(|(k, _)| *k == composed).map_or(composed.clone(), |(_, v)| (*v).to_owned())
}
