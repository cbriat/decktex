//! A presentation as a beamer document: one frame a slide, each shape placed where it is on the
//! slide (textpos), its text with its size, weight, slant, colour, alignment and lists, equations
//! as LaTeX (numbered ones in `equation` with their `\label`), references as `\ref`/`\eqref`,
//! overlays as `\pause`, `\onslide<…>`, `\only<…>`, `\alert<…>` and `\item<…>`, pictures as
//! `\includegraphics` of files written beside the document, speaker notes as `\note`.
//!
//! The source is meant to be read and corrected by hand: what has no LaTeX counterpart here
//! (autoshapes' fills and outlines, charts, slide backgrounds, picture crops) is left as a
//! comment that says so.

use std::fmt::Write as _;

use deckcraft_model::overlay::{OverlayPlan, Range};
use deckcraft_model::resolve::{self, Ctx};
use deckcraft_model::text::{Align, Bullet, Paragraph, RunKind, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeKind, Slide};

/// A beamer document and the files it reads (name, bytes), beside it.
pub struct TexExport {
    pub tex: String,
    pub files: Vec<(String, Vec<u8>)>,
    /// What could not be carried over, in words.
    pub notes: Vec<String>,
}

/// LaTeX's special characters escaped in plain text.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '$' => out.push_str("\\$"),
            '&' => out.push_str("\\&"),
            '#' => out.push_str("\\#"),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            '^' => out.push_str("\\^{}"),
            '~' => out.push_str("\\~{}"),
            '\u{b}' => out.push_str("\\\\"),
            '\t' => out.push_str("\\quad "),
            _ => out.push(c),
        }
    }
    out
}

/// A length in PostScript points, as LaTeX reads it.
fn bp(v: f64) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    format!("{}bp", (v * 100.0).round() / 100.0)
}

/// An overlay specification as written in the source: `<2->`.
fn spec(s: &str) -> String {
    format!("<{}>", s.trim().trim_start_matches('<').trim_end_matches('>'))
}

/// What the export gathers as it goes: the pictures it writes (`stem-1.png`…) and its notes.
struct Writer<'a> {
    doc: &'a Presentation,
    stem: &'a str,
    files: Vec<(String, Vec<u8>)>,
    by_media: Vec<(deckcraft_model::MediaId, String)>,
    notes: Vec<String>,
    /// The slide being written (0-based) and its overlay steps.
    slide: usize,
    plan: OverlayPlan,
}

impl Writer<'_> {
    /// The file name of a picture LaTeX can include, written once.
    fn picture(&mut self, media: deckcraft_model::MediaId) -> Option<String> {
        if let Some((_, name)) = self.by_media.iter().find(|(m, _)| *m == media) {
            return Some(name.clone());
        }
        let item = self.doc.media(media)?;
        // PNG, JPEG and PDF go as they are; other pictures (GIF, BMP, TIFF, WebP…) as PNG.
        let (ext, bytes) = match item.content_type.as_str() {
            "image/png" => ("png", item.data.to_vec()),
            "image/jpeg" | "image/jpg" => ("jpg", item.data.to_vec()),
            "application/pdf" => ("pdf", item.data.to_vec()),
            t if t.starts_with("image/") => ("png", as_png(&item.data)?),
            _ => return None,
        };
        let name = format!("{}-{}.{ext}", self.stem, self.files.len() + 1);
        self.files.push((name.clone(), bytes));
        self.by_media.push((media, name.clone()));
        Some(name)
    }

    fn note(&mut self, what: String) {
        self.notes.push(format!("slide {}: {what}", self.slide + 1));
    }

    /// The steps (shape, paragraph) shows on, when not all: `2-`, `1-3`…
    fn steps(&self, shape: deckcraft_model::ShapeId, para: Option<usize>) -> Option<String> {
        self.plan.items.iter().find(|i| i.shape == shape && i.paragraph == para).map(|i| ranges(&i.ranges))
    }

    /// The steps (shape, paragraph) shows in the alert colour on.
    fn alert(&self, shape: deckcraft_model::ShapeId, para: Option<usize>) -> Option<String> {
        self.plan.alerts.iter().find(|i| i.shape == shape && i.paragraph == para).map(|i| ranges(&i.ranges))
    }
}

/// Steps as an overlay specification: `2-`, `1-3`, `1,3-`.
fn ranges(r: &[Range]) -> String {
    r.iter()
        .map(|r| match r.to {
            None => format!("{}-", r.from),
            Some(to) if to == r.from => r.from.to_string(),
            Some(to) => format!("{}-{to}", r.from),
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// A picture DeckCraft can read, as PNG.
fn as_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = deckcraft_render::decode_image(bytes)?;
    let (width, height) = img.dimensions();
    // The renderer's images are premultiplied.
    let mut pixels = img.into_raw();
    for px in pixels.chunks_exact_mut(4) {
        let a = u32::from(px[3]);
        for c in &mut px[..3] {
            *c = ((u32::from(*c) * a + 127) / 255) as u8;
        }
    }
    Some(deckcraft_render::Image { width, height, pixels }.to_png())
}

/// `doc` as a beamer document whose pictures are named after `stem`.
pub fn beamer(doc: &Presentation, stem: &str) -> TexExport {
    let mut out = Writer { doc, stem, files: Vec::new(), by_media: Vec::new(), notes: Vec::new(), slide: 0, plan: OverlayPlan::default() };
    let sans = doc.masters.first().is_none_or(|m| deckcraft_tex::is_sans_family(&m.theme.fonts.minor.latin));
    let preamble = deckcraft_tex::equation_preamble(doc, sans);
    let mut tex = String::new();
    let _ = writeln!(tex, "% Written by DeckCraft from “{}”.", doc.props.title.replace('\n', " "));
    let _ = writeln!(tex, "% Each shape is placed where it is on its slide (textpos); edit freely.");
    if !preamble.contains("\\documentclass") {
        tex.push_str("\\documentclass{beamer}\n");
    }
    tex.push_str(preamble.trim_end());
    tex.push('\n');
    let (w, h) = (doc.slide_size.width, doc.slide_size.height);
    let _ = writeln!(tex, "\\geometry{{paperwidth={},paperheight={}}}", bp(w), bp(h));
    tex.push_str("\\setbeamertemplate{navigation symbols}{}\n");
    tex.push_str("\\usepackage[absolute,overlay]{textpos}\n\\usepackage{tikz}\n\\usetikzlibrary{arrows.meta,fadings}\n");
    let mut charts = false;
    for sl in &doc.slides {
        deckcraft_model::walk(&sl.shapes, &mut |sh, _| charts |= matches!(sh.kind, ShapeKind::Chart(_)));
    }
    if charts {
        tex.push_str("\\usepackage{pgfplots}\n\\pgfplotsset{compat=1.18}\n");
    }
    tex.push_str("\\setlength{\\parindent}{0pt}\n\\begin{document}\n");
    for (i, slide) in doc.slides.iter().enumerate() {
        if slide.hidden {
            let _ = writeln!(tex, "\n% Slide {} is hidden: left out.", i + 1);
            continue;
        }
        let _ = writeln!(tex, "\n% Slide {}", i + 1);
        tex.push_str("\\begin{frame}[plain]\n");
        out.slide = i;
        // The steps the slide show plays, written out (a `\pause` before a placed block would not
        // cover it): beamer counts them the same way.
        out.plan = deckcraft_model::overlay::plan(slide);
        frame(&mut tex, &mut out, slide);
        let speaker = slide.notes.paragraphs.iter().map(Paragraph::text).collect::<Vec<_>>().join("\n").trim().to_owned();
        if !speaker.is_empty() {
            let _ = writeln!(tex, "\\note{{{}}}", escape(&speaker).replace('\n', "\\par "));
        }
        tex.push_str("\\end{frame}\n");
    }
    tex.push_str("\\end{document}\n");
    TexExport { tex, files: out.files, notes: out.notes }
}

/// A slide's shapes, in z-order (reading order for overlays).
fn frame(tex: &mut String, out: &mut Writer, slide: &Slide) {
    let Some(ctx) = Ctx::for_slide(out.doc, slide) else { return };
    for shape in &slide.shapes {
        let x = resolve::xfrm(&ctx, shape);
        shape_tex(tex, out, &ctx, shape, (x.x, x.y, x.w, x.h));
    }
}

/// A shape at (x, y, w, h) on the slide.
fn shape_tex(tex: &mut String, out: &mut Writer, ctx: &Ctx, shape: &Shape, (x, y, w, h): (f64, f64, f64, f64)) {
    let paused = shape.overlay.as_ref().is_some_and(|o| o.pause);
    let name = if shape.name.is_empty() { "shape".to_owned() } else { shape.name.replace('\n', " ") };
    let body = match &shape.kind {
        ShapeKind::Group { children, child } => {
            // Children are placed in the group's own space: map it onto the group's box.
            let (kx, ky) = (if child.w > 0.0 { w / child.w } else { 1.0 }, if child.h > 0.0 { h / child.h } else { 1.0 });
            for c in children {
                let cx = c.xfrm.unwrap_or_default();
                shape_tex(tex, out, ctx, c, (x + (cx.x - child.x) * kx, y + (cx.y - child.y) * ky, cx.w * kx, cx.h * ky));
            }
            return;
        }
        ShapeKind::Picture { fill } => match out.picture(fill.media) {
            Some(file) => format!("\\includegraphics[width={},height={}]{{{file}}}\n", bp(w), bp(h)),
            None => {
                out.note(format!("a picture in a format LaTeX cannot include (“{name}”)"));
                format!("% picture “{name}”: its format cannot be included by LaTeX\n")
            }
        },
        ShapeKind::Media(clip) => {
            let link = if shape.descr.contains("http") { format!(" ({})", shape.descr.replace('\n', " ")) } else { String::new() };
            let poster = clip.poster.and_then(|m| out.picture(m));
            out.note("a video stays a still picture".to_owned());
            match poster {
                Some(file) => format!("% video “{name}”{link}: its first frame\n\\includegraphics[width={},height={}]{{{file}}}\n", bp(w), bp(h)),
                None => format!("% video “{name}”{link}\n"),
            }
        }
        ShapeKind::Table(t) => table_tex(t, w),
        ShapeKind::Chart(c) => match super::tikz::chart(ctx, c, w, h) {
            Some(drawing) => drawing,
            // Chart types without a pgfplots counterpart here: DeckCraft's own drawing of it.
            None => match chart_picture(out, shape) {
                Some(file) => {
                    format!("% chart “{name}” ({:?}) as a picture\n\\includegraphics[width={},height={}]{{{file}}}\n", c.kind, bp(w), bp(h))
                }
                None => {
                    out.note(format!("chart “{name}” left out"));
                    format!("% chart “{name}” left out\n")
                }
            },
        },
        ShapeKind::Shape | ShapeKind::Connector { .. } => {
            // The outline, fill and line (TikZ) under the text.
            if let Some(drawing) = super::tikz::shape(ctx, shape, w, h) {
                let _ = writeln!(tex, "% {name} (drawing)");
                if paused {
                    tex.push_str("% \\pause\n");
                }
                let (open, close) = wrap(out.steps(shape.id, None).as_deref(), false, None);
                let _ = writeln!(tex, "\\begin{{textblock*}}{{{}}}({},{})", bp(w), bp(x), bp(y));
                tex.push_str(&open);
                tex.push_str(&drawing);
                tex.push_str(&close);
                tex.push_str("\\end{textblock*}\n");
            }
            match &shape.text {
                Some(t) if t.latex.is_some() => t.latex.as_ref().map(|l| format!("{}\n", l.source.trim_end())).unwrap_or_default(),
                Some(t) if !t.is_empty() => text_tex(out, ctx, shape, t),
                _ => return,
            }
        }
        _ => {
            let _ = writeln!(tex, "% “{name}” has no LaTeX counterpart here: left out");
            out.note(format!("“{name}” left out"));
            return;
        }
    };
    // The text area: the shape's box less its insets.
    let b = resolve::body(ctx, shape);
    let (l, t, r) = (b.inset_l.unwrap_or(7.2), b.inset_t.unwrap_or(3.6), b.inset_r.unwrap_or(7.2));
    let (bx, by, bw) =
        if matches!(shape.kind, ShapeKind::Shape | ShapeKind::Connector { .. }) { (x + l, y + t, (w - l - r).max(1.0)) } else { (x, y, w) };
    let _ = writeln!(tex, "% {name}");
    if paused {
        tex.push_str("% \\pause\n");
    }
    // (`textblock*` takes lengths: its width and where its top-left corner goes on the page.)
    let _ = writeln!(tex, "\\begin{{textblock*}}{{{}}}({},{})", bp(bw), bp(bx), bp(by));
    let (mut open, mut close) = wrap(out.steps(shape.id, None).as_deref(), false, out.alert(shape.id, None).as_deref());
    // Text the shape centres or sets at its bottom: a box as tall as its text area.
    let anchor = match b.anchor {
        Some(deckcraft_model::text::Anchor::Middle) => Some("c"),
        Some(deckcraft_model::text::Anchor::Bottom) => Some("b"),
        _ => None,
    };
    if let Some(pos) = anchor.filter(|_| matches!(shape.kind, ShapeKind::Shape | ShapeKind::Connector { .. }))
        && shape.text.as_ref().is_some_and(|t| !t.is_empty())
    {
        let tall = (h - t - b.inset_b.unwrap_or(3.6)).max(1.0);
        open.push_str(&format!("\\begin{{minipage}}[t][{}][{pos}]{{{}}}\n", bp(tall), bp(bw)));
        close.insert_str(0, "\\end{minipage}\n");
    }
    tex.push_str(&open);
    tex.push_str(&body);
    tex.push_str(&close);
    tex.push_str("\\end{textblock*}\n");
}

fn round(v: f64) -> String {
    format!("{}", (v * 100.0).round() / 100.0)
}

/// DeckCraft's drawing of shape `shape` (a chart) on the slide being written, as a PNG file.
fn chart_picture(out: &mut Writer, shape: &Shape) -> Option<String> {
    let slide = out.doc.slides.get(out.slide)?;
    let image = deckcraft_render::render_shape(out.doc, slide, shape.id, 3.0)?;
    let name = format!("{}-{}.png", out.stem, out.files.len() + 1);
    out.files.push((name.clone(), image.to_png()));
    Some(name)
}

/// What steps (`\onslide`, or `\only` when hidden text takes no room) and an alert put around a
/// shape's or paragraph's text.
fn wrap(steps: Option<&str>, only: bool, alert: Option<&str>) -> (String, String) {
    let mut open = String::new();
    let mut close = String::new();
    if let Some(steps) = steps {
        let cmd = if only { "only" } else { "onslide" };
        let _ = write!(open, "\\{cmd}{}{{", spec(steps));
        close.insert(0, '}');
    }
    if let Some(alert) = alert {
        let _ = write!(open, "\\alert{}{{", spec(alert));
        close.insert(0, '}');
    }
    if !open.is_empty() {
        close.push('\n');
    }
    (open, close)
}

/// A table as a tabular of its cells' text, its columns sharing the width.
fn table_tex(t: &deckcraft_model::table::Table, w: f64) -> String {
    let cols = t.rows.first().map_or(0, |r| r.cells.len()).max(1);
    let mut out = format!("\\begin{{tabular}}{{{}}}\n", format!("p{{{}}}", bp(w / cols as f64 - 12.0)).repeat(cols));
    for row in &t.rows {
        let cells: Vec<String> =
            row.cells.iter().map(|c| escape(&c.text.paragraphs.iter().map(Paragraph::text).collect::<Vec<_>>().join(" "))).collect();
        let _ = writeln!(out, "{} \\\\", cells.join(" & "));
    }
    out.push_str("\\end{tabular}\n");
    out
}

/// The list a paragraph is an item of: `itemize`, `enumerate` or none.
fn list_of(bullet: &Option<Bullet>) -> Option<&'static str> {
    match bullet {
        Some(Bullet::Char { .. } | Bullet::Picture { .. }) => Some("itemize"),
        Some(Bullet::AutoNum { .. }) => Some("enumerate"),
        Some(Bullet::None) | None => None,
    }
}

/// A text body: its paragraphs with their lists, sizes, alignment and overlays.
fn text_tex(w: &Writer, ctx: &Ctx, shape: &Shape, body: &TextBody) -> String {
    let doc = w.doc;
    let mut out = String::new();
    // The lists open around the current paragraph: (environment, level).
    let mut open: Vec<(&'static str, u8)> = Vec::new();
    for p in &body.paragraphs {
        let props = resolve::para(ctx, shape, p);
        // An empty paragraph is no item: it ends the lists around it.
        let blank = p.runs.iter().all(|r| r.content().trim().is_empty());
        let list = if blank { None } else { list_of(&props.bullet) };
        // Close lists deeper than this paragraph, or of another kind at its level.
        while let Some(&(env, level)) = open.last() {
            if level > p.level || (level == p.level && Some(env) != list) || list.is_none() {
                let _ = writeln!(out, "\\end{{{env}}}");
                open.pop();
            } else {
                break;
            }
        }
        if let Some(env) = list
            && open.last().is_none_or(|&(_, level)| level < p.level)
        {
            let _ = writeln!(out, "\\begin{{{env}}}");
            open.push((env, p.level));
        }
        let pi = out_index(body, p);
        if p.overlay.as_ref().is_some_and(|o| o.pause) {
            out.push_str("% \\pause\n");
        }
        let steps = w.steps(shape.id, Some(pi));
        let alert = w.alert(shape.id, Some(pi));
        let only = w.plan.collapsing.contains(&(shape.id, pi));
        let size = p
            .runs
            .iter()
            .find(|r| matches!(r.kind, RunKind::Text))
            .map(|r| resolve::run(ctx, shape, p, &r.props))
            .or_else(|| Some(resolve::run(ctx, shape, p, &p.end_props)))
            .and_then(|r| r.size)
            .unwrap_or(18.0);
        // Shrink-to-fit text is set at the size the slide shows it.
        let scale = match &body.body.autofit {
            Some(deckcraft_model::text::AutoFit::Shrink { font_scale: Some(f), .. }) if *f > 0.0 => *f,
            _ => 1.0,
        };
        let size = size * scale;
        let text = runs_tex(doc, ctx, shape, p, size, scale);
        let sized = format!("\\fontsize{{{}}}{{{}}}\\selectfont ", round(size), round(size * 1.2));
        // PowerPoint's spacing around paragraphs: points, or a share of a line.
        let line = size * 1.2;
        let space = |sp: &Option<deckcraft_model::text::Spacing>| match sp {
            Some(deckcraft_model::text::Spacing::Pts(v)) => *v,
            Some(deckcraft_model::text::Spacing::Pct(f)) => f * line,
            None => 0.0,
        };
        let (before, after) = (space(&props.space_before), space(&props.space_after));
        if before > 0.05 && list.is_none() {
            let _ = writeln!(out, "\\vspace{{{}}}", bp(before));
        }
        // An empty paragraph is an empty line, as tall as its text would be.
        if blank {
            let _ = writeln!(out, "{{{sized}\\mbox{{}}\\par}}");
            continue;
        }
        let align = match props.align {
            Some(Align::Center) => "\\centering ",
            Some(Align::Right) => "\\raggedleft ",
            _ => "",
        };
        if list.is_some() {
            // An item's steps go on `\item<…>` (an \only around its text when it takes no room).
            let item_spec = if only { None } else { steps.clone() };
            // The paragraph's own bullet character; numbered lists keep LaTeX's numbers.
            let label = match &props.bullet {
                Some(Bullet::Char { char }) => format!("[{}]", escape(char)),
                _ => String::new(),
            };
            let item = item_spec.map_or_else(|| format!("\\item{label} "), |s| format!("\\item{}{label} ", spec(&s)));
            let (o, c) = wrap(if only { steps.as_deref() } else { None }, only, alert.as_deref());
            let _ = writeln!(out, "{item}{o}{{{sized}{text}}}{}", c.trim_end());
        } else {
            let (o, c) = wrap(steps.as_deref(), only, alert.as_deref());
            let _ = writeln!(out, "{o}{{{align}{sized}{text}\\par}}{}", c.trim_end());
            if after > 0.05 {
                let _ = writeln!(out, "\\vspace{{{}}}", bp(after));
            }
        }
    }
    while let Some((env, _)) = open.pop() {
        let _ = writeln!(out, "\\end{{{env}}}");
    }
    out
}

/// `p`'s index in `body`.
fn out_index(body: &TextBody, p: &Paragraph) -> usize {
    body.paragraphs.iter().position(|q| std::ptr::eq(q, p)).unwrap_or(0)
}

/// A paragraph's runs: text with its weight, slant, underline and colour; equations; references.
fn runs_tex(_doc: &Presentation, ctx: &Ctx, shape: &Shape, p: &Paragraph, para_size: f64, scale: f64) -> String {
    let mut out = String::new();
    for r in &p.runs {
        match &r.kind {
            RunKind::Equation { latex, display, numbered } => {
                let latex = latex.trim();
                if *display && (*numbered || latex.contains("\\label")) {
                    let _ = write!(out, "\\begin{{equation}}\n{latex}\n\\end{{equation}}");
                } else if *display {
                    // In its line, as the slide shows it (a displayed equation's paragraph is centred).
                    let _ = write!(out, "$\\displaystyle {latex}$");
                } else {
                    let _ = write!(out, "${latex}$");
                }
            }
            RunKind::Ref { label, paren } => {
                let _ = write!(out, "\\{}{{{label}}}", if *paren { "eqref" } else { "ref" });
            }
            RunKind::Math { omml } => match deckcraft_text::omml_to_latex(omml) {
                Some((latex, true)) => {
                    let _ = write!(out, "$\\displaystyle {latex}$");
                }
                Some((latex, false)) => {
                    let _ = write!(out, "${latex}$");
                }
                None => out.push_str("% (an equation that could not be converted)\n"),
            },
            _ => {
                let text = r.content();
                if text.is_empty() {
                    continue;
                }
                let props = resolve::run(ctx, shape, p, &r.props);
                let mut s = escape(text);
                if props.bold == Some(true) {
                    s = format!("\\textbf{{{s}}}");
                }
                if props.italic == Some(true) {
                    s = format!("\\textit{{{s}}}");
                }
                if props.underline.as_deref().is_some_and(|u| u != "none") {
                    s = format!("\\underline{{{s}}}");
                }
                let c = resolve::text_color(ctx, &props);
                if (c.r, c.g, c.b) != (0, 0, 0) {
                    s = format!("\\textcolor[RGB]{{{},{},{}}}{{{s}}}", c.r, c.g, c.b);
                }
                // A run of another size than its paragraph's first.
                if let Some(size) = props.size.map(|v| v * scale)
                    && (size - para_size).abs() > 0.1
                {
                    s = format!("{{\\fontsize{{{}}}{{{}}}\\selectfont {s}}}", round(size), round(size * 1.2));
                }
                out.push_str(&s);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{beamer, escape};
    use crate::Session;

    #[test]
    fn special_characters_are_escaped() {
        assert_eq!(escape("50% & $x_1$ #2 {a}"), "50\\% \\& \\$x\\_1\\$ \\#2 \\{a\\}");
    }

    #[test]
    fn a_slide_becomes_a_frame_with_its_text_equations_and_overlays() {
        let mut s = Session::with_new();
        s.execute("insert.textBox", &json!({"rect": [40, 60, 400, 200]})).unwrap();
        s.execute("text.insert", &json!({"text": "First & foremost\nSecond"})).unwrap();
        s.execute("text.insertEquation", &json!({"latex": "\\frac{a}{b}"})).unwrap();
        s.execute("text.select", &json!({"anchor": [1, 0], "caret": [1, 0]})).unwrap();
        s.execute("overlay.pause", &json!({})).unwrap();
        s.execute("overlay.alert", &json!({"spec": "3"})).unwrap();
        let out = beamer(&s.doc().unwrap().doc, "deck");
        let tex = &out.tex;
        assert!(tex.contains("\\begin{frame}[plain]") && tex.contains("\\end{document}"));
        assert!(tex.contains("First \\& foremost"), "text is escaped");
        assert!(tex.contains("$\\frac{a}{b}$"), "the equation is LaTeX");
        // The pause is written as the steps it gives: the paragraph after it shows from step 2.
        let steps = tex.find("\\onslide<2->{").expect("steps from the pause");
        assert!(steps < tex.find("Second").unwrap() && steps > tex.find("foremost").unwrap());
        assert!(tex.contains("% \\pause"));
        assert!(tex.contains("\\alert<3>{"));
        assert!(tex.contains("\\begin{textblock*}"));
    }
}
