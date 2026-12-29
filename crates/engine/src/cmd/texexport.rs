//! A presentation as a beamer document: one frame a slide, each shape placed where it is on the
//! slide (textpos), its text with its size, weight, slant, colour, alignment and lists, equations
//! as LaTeX (numbered ones in `equation` with their `\label`), references as `\ref`/`\eqref`,
//! overlays and animations as the steps the show plays (`\onslide<…>`, `\only<…>`, `\alert<…>`), pictures as
//! `\includegraphics` of files written beside the document, speaker notes as `\note`. The
//! backgrounds and the master and layout graphics behind the slides are one macro a layout
//! (`\dcbackdropA`…), called at the top of each frame; the deck's typefaces are set with fontspec
//! when LuaLaTeX or XeLaTeX typesets it, each one only if it is installed.
//!
//! The source is meant to be read and corrected by hand: what has no LaTeX counterpart here
//! (picture crops, shadows, picture and pattern fills in shapes) is left out, with a comment or
//! a note that says so.

use std::cell::RefCell;
use std::fmt::Write as _;

use deckcraft_model::nav;
use deckcraft_model::overlay::{OverlayPlan, Planned, Range};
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
    /// Pictures written with their colour adjustments: (picture, adjustments, file name).
    adjusted: Vec<(deckcraft_model::MediaId, String, String)>,
    notes: Vec<String>,
    /// The slide being written (0-based) and its overlay steps.
    slide: usize,
    plan: OverlayPlan,
    /// Writing the graphics behind a slide: they take no overlays.
    backdrop: bool,
    /// The family body text is set in (the theme's body font), when fontspec sets the deck's
    /// typefaces; `None` keeps Latin Modern and every run in it.
    body_font: Option<String>,
    /// The other families runs use, each switched to by `\dcfontA`, `\dcfontB`…
    fonts: RefCell<Vec<String>>,
    /// The blocks' environments met, with their title and body colours (the first of each).
    blocks: Vec<(&'static str, deckcraft_model::Rgba, deckcraft_model::Rgba)>,
    /// The first block's title size, in points.
    block_title_size: Option<f64>,
    /// The footnotes met on the slide being written, in order (their texts as LaTeX).
    footnotes: RefCell<Vec<String>>,
    /// On an outline slide, the section it opens (`Some(None)`: all sections): its list is
    /// written as `\tableofcontents`.
    toc: Option<Option<usize>>,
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
            // SVG as a PDF of the same drawing (LaTeX includes PDF, not SVG); else as PNG.
            "image/svg+xml" => match deckcraft_pdf::svg_as_pdf(&item.data) {
                Some(pdf) => ("pdf", pdf),
                None => ("png", as_png(&item.data)?),
            },
            // EMF and WMF as a PDF of their vectors too; else as PNG.
            "image/x-emf" | "image/emf" | "image/x-wmf" | "image/wmf" => match deckcraft_pdf::metafile_as_pdf(&item.data) {
                Some(pdf) => ("pdf", pdf),
                None => ("png", as_png(&item.data)?),
            },
            t if t.starts_with("image/") => ("png", as_png(&item.data)?),
            _ => return None,
        };
        let name = format!("{}-{}.{ext}", self.stem, self.files.len() + 1);
        self.files.push((name.clone(), bytes));
        self.by_media.push((media, name.clone()));
        Some(name)
    }

    /// The file name of `fill`'s picture as the slide draws it: with its colour adjustments
    /// (recolouring, brightness, contrast…) applied, written once for each look; the picture as
    /// it is when it has none.
    fn adjusted_picture(&mut self, ctx: &Ctx, fill: &deckcraft_model::style::PictureFill) -> Option<String> {
        let mut adjust = fill.adjust.clone();
        if let Some((dark, light)) = &adjust.duotone {
            let rgb = |c: &deckcraft_model::style::ColorRef| deckcraft_model::style::ColorRef::rgb(ctx.color(c, None));
            adjust.duotone = Some((rgb(dark), rgb(light)));
        }
        let key = format!("{adjust:?}");
        if let Some((_, _, name)) = self.adjusted.iter().find(|(m, k, _)| *m == fill.media && *k == key) {
            return Some(name.clone());
        }
        let png = self.doc.media(fill.media).and_then(|item| deckcraft_render::adjusted_picture_png(&item.data, &adjust));
        let Some(png) = png else { return self.picture(fill.media) };
        let name = format!("{}-{}.png", self.stem, self.files.len() + 1);
        self.files.push((name.clone(), png));
        self.adjusted.push((fill.media, key, name.clone()));
        Some(name)
    }

    /// The switch to `family` for a run, when it is not the body text's.
    fn font_switch(&self, family: &str) -> Option<String> {
        let body = self.body_font.as_deref()?;
        if family.is_empty() || family.eq_ignore_ascii_case(body) {
            return None;
        }
        let mut fonts = self.fonts.borrow_mut();
        let i = fonts.iter().position(|f| f.eq_ignore_ascii_case(family)).unwrap_or_else(|| {
            fonts.push(family.to_owned());
            fonts.len() - 1
        });
        Some(format!("\\dcfont{}", deckcraft_tex::fonts::letters(i)))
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

    /// The steps a dimmed code line ([`deckcraft_model::overlay::CODE_STEPS_TAG`]) shows fully on.
    fn undimmed(&self, shape: deckcraft_model::ShapeId, para: Option<usize>) -> Option<String> {
        self.plan.dims.iter().find(|i| i.shape == shape && i.paragraph == para).map(|i| ranges(&i.ranges))
    }
}

/// The steps of slide `i` as beamer writes them: for each shape and paragraph that does not show
/// on every step, the steps it shows on; what shows in the alert colour; paragraphs that take no
/// room while hidden. Read from the slide show's own timeline, so overlays (`\pause`, steps) and
/// animations (on click, with or after the previous one, paragraph by paragraph, exits) give the
/// steps the show plays, the PDF's page per step included. Step `k` of the show is beamer's `k+1`.
fn steps_plan(doc: &Presentation, i: usize) -> OverlayPlan {
    let n = deckcraft_render::show_steps(doc, i);
    let states: Vec<_> = (0..=n).map(|k| deckcraft_render::step_states(doc, i, k)).collect();
    let mut plan = OverlayPlan { steps: n as u32 + 1, ..OverlayPlan::default() };
    let Some(slide) = doc.slides.get(i) else { return plan };
    // A group's children are written one by one: each shows where its group shows too.
    fn walk(shapes: &[Shape], shown: &[bool], states: &[impl Fn(deckcraft_model::ShapeId) -> deckcraft_render::ShapeState], plan: &mut OverlayPlan) {
        for shape in shapes {
            let st: Vec<_> = states.iter().map(|f| f(shape.id)).collect();
            let vis: Vec<bool> = st.iter().zip(shown).map(|(s, up)| s.visible && *up).collect();
            if vis.iter().any(|v| !v) {
                plan.items.push(Planned { shape: shape.id, paragraph: None, ranges: step_ranges(&vis) });
            }
            let ink: Vec<bool> = st.iter().map(|s| s.ink.is_some()).collect();
            if ink.iter().any(|v| *v) {
                plan.alerts.push(Planned { shape: shape.id, paragraph: None, ranges: step_ranges(&ink) });
            }
            let paras: std::collections::BTreeSet<usize> = st.iter().flat_map(|s| s.paras.iter().map(|(p, _)| *p)).collect();
            for p in paras {
                let para = |s: &deckcraft_render::ShapeState| s.paras.iter().find(|(q, _)| *q == p).map(|(_, ps)| *ps).unwrap_or_default();
                let ps: Vec<_> = st.iter().map(para).collect();
                let vis: Vec<bool> = ps.iter().map(|s| s.visible && !s.collapse).collect();
                if vis.iter().any(|v| !v) {
                    plan.items.push(Planned { shape: shape.id, paragraph: Some(p), ranges: step_ranges(&vis) });
                }
                let ink: Vec<bool> = ps.iter().map(|s| s.ink.is_some()).collect();
                if ink.iter().any(|v| *v) {
                    plan.alerts.push(Planned { shape: shape.id, paragraph: Some(p), ranges: step_ranges(&ink) });
                }
                if ps.iter().any(|s| s.collapse) {
                    plan.collapsing.push((shape.id, p));
                }
                // A code line dimmed on some steps: the steps it shows fully on.
                let full: Vec<bool> = ps.iter().map(|s| s.opacity > 0.99).collect();
                if ps.iter().any(|s| s.visible && s.opacity < 0.99 && s.opacity > 0.01) {
                    plan.dims.push(Planned { shape: shape.id, paragraph: Some(p), ranges: step_ranges(&full) });
                }
            }
            if let ShapeKind::Group { children, .. } = &shape.kind {
                walk(children, &vis, states, plan);
            }
        }
    }
    walk(&slide.shapes, &vec![true; states.len()], &states, &mut plan);
    plan
}

/// The steps a shape shows on (`on[k]`: after `k` clicks) as beamer's ranges, from 1; one that
/// never shows gets step 0, which beamer never shows.
fn step_ranges(on: &[bool]) -> Vec<Range> {
    let mut out = Vec::new();
    let mut start = None;
    for (k, v) in on.iter().enumerate() {
        match (v, start) {
            (true, None) => start = Some(k as u32 + 1),
            (false, Some(from)) => {
                out.push(Range { from, to: Some(k as u32) });
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        out.push(Range { from, to: None });
    }
    if out.is_empty() {
        out.push(Range { from: 0, to: Some(0) });
    }
    out
}

/// The reference list as a beamer frame: natbib's `thebibliography`, each entry with the label
/// its citations show, so it typesets without running BibTeX (the entries are also written to
/// `<stem>.bib`).
fn references_frame(doc: &Presentation) -> String {
    use deckcraft_model::bib;
    let keys = bib::cited_keys(doc);
    let (style, kept) = doc.latex.as_ref().map_or((bib::CiteStyle::default(), vec![]), |l| (l.cite_style, l.references.clone()));
    let mut entries: Vec<bib::BibEntry> = kept.into_iter().filter(|e| keys.contains(&e.key)).collect();
    bib::sort_for_list(&mut entries, style, &keys);
    let labels = bib::labels(style, &entries, &keys);
    // The title as the deck's titles are (size and colour of its title style), the entries at
    // 12 pt from the top; no "I, II…" on the frames it breaks into, no icons before the entries.
    let (size, colour) = doc
        .masters
        .first()
        .map(|m| {
            let level = m.title_style.level(0);
            let ctx = Ctx::for_master(doc, m);
            let colour = match level.and_then(|l| l.run.fill.as_ref()) {
                Some(deckcraft_model::Fill::Solid { color }) => ctx.color(color, None),
                _ => ctx.color(&deckcraft_model::ColorRef::scheme(deckcraft_model::SchemeSlot::Tx1), None),
            };
            (level.and_then(|l| l.run.size).unwrap_or(44.0), colour)
        })
        .unwrap_or((44.0, deckcraft_model::Rgba::BLACK));
    let item = if style == bib::CiteStyle::Numeric { "[text]" } else { "{}" };
    let mut out = format!(
        "\\setbeamertemplate{{frametitle continuation}}{{}}\\setbeamertemplate{{bibliography item}}{item}\n\\begin{{frame}}[t,allowframebreaks]\n\\frametitle{{\\fontsize{{{}}}{{{}}}\\selectfont\\color[RGB]{{{},{},{}}}References}}\n\\fontsize{{12}}{{14.4}}\\selectfont\n\\begin{{thebibliography}}{{99}}\n",
        round(size),
        round(size * 1.2),
        colour.r,
        colour.g,
        colour.b
    );
    for e in &entries {
        let text: String =
            bib::reference(e).into_iter().map(|(t, italic)| if italic { format!("\\emph{{{}}}", escape(&t)) } else { escape(&t) }).collect();
        match (style, labels.by_key.get(&e.key)) {
            // natbib's author-year label: "Aoki et~al.(2019)".
            (bib::CiteStyle::AuthorYear, Some((authors, year, _))) => {
                let _ = writeln!(out, "\\bibitem[{}({year})]{{{}}} {text}", escape(authors).replace(" et al.", " et~al."), e.key);
            }
            _ => {
                let _ = writeln!(out, "\\bibitem{{{}}} {text}", e.key);
            }
        }
    }
    out.push_str("\\end{thebibliography}\n\\end{frame}\n");
    out
}

/// An outline slide's list as beamer's table of contents, looking as the slide shows it: numbered
/// sections at the list's size, the one the slide opens (`current`) bold in the theme's main
/// colour and the others greyed. (`\tableofcontents` reads the `.toc` file: run LaTeX twice.)
fn toc_tex(ctx: &Ctx, shape: &Shape, body: &TextBody, current: Option<usize>) -> String {
    let first = body.paragraphs.first();
    let size = first.map(|p| resolve::run(ctx, shape, p, &p.end_props)).and_then(|r| r.size).unwrap_or(24.0);
    let gap = first.and_then(|p| match resolve::para(ctx, shape, p).space_before {
        Some(deckcraft_model::text::Spacing::Pts(v)) => Some(v),
        _ => None,
    });
    let rgb = |c: deckcraft_model::Rgba| format!("\\color[RGB]{{{},{},{}}}", c.r, c.g, c.b);
    let text = ctx.color(&deckcraft_model::ColorRef::scheme(deckcraft_model::SchemeSlot::Tx1), None);
    let main = ctx.color(&deckcraft_model::ColorRef::scheme(deckcraft_model::SchemeSlot::Accent1), None);
    // Greyed: the text colour at 40% over white.
    let grey = deckcraft_model::Rgba {
        r: (255.0 - 0.4 * (255.0 - f64::from(text.r))).round() as u8,
        g: (255.0 - 0.4 * (255.0 - f64::from(text.g))).round() as u8,
        b: (255.0 - 0.4 * (255.0 - f64::from(text.b))).round() as u8,
        a: 255,
    };
    // Each entry a box as tall as its line and the gap above it, stacked with no glue between
    // (beamer stacks them as boxes after a `\\vspace*{-.5em}`, with a `\\vfill` between them, or a
    // `\\vskip1.5em` when other sections' subsections are hidden: so none are).
    let gap = gap.unwrap_or(12.0);
    let entry = |colour: String, bold: bool| {
        let name = if bold { "\\textbf{\\inserttocsectionnumber.~\\inserttocsection}" } else { "\\inserttocsectionnumber.~\\inserttocsection" };
        format!(
            "\\vbox to {}{{\\vskip{}\\hbox{{\\fontsize{{{}}}{{{}}}\\selectfont{colour}\\vrule height {} depth {} width 0pt{name}}}\\vss}}",
            bp(gap + size * 1.2),
            bp(gap),
            round(size),
            round(size * 1.2),
            bp(size * 0.9),
            bp(size * 0.3)
        )
    };
    let mut out = String::from("\\baselineskip=0pt\\lineskip=0pt\\lineskiplimit=0pt\\vspace*{.5em}\\vspace*{-");
    let _ = writeln!(out, "{}}}", bp(gap));
    match current {
        Some(_) => {
            let _ = writeln!(out, "\\setbeamertemplate{{section in toc}}{{{}}}", entry(rgb(main), true));
            let _ = writeln!(out, "\\setbeamertemplate{{section in toc shaded}}{{{}}}", entry(rgb(grey), false));
            out.push_str("\\tableofcontents[sectionstyle=show/shaded,subsectionstyle=show]\n");
        }
        None => {
            let _ = writeln!(out, "\\setbeamertemplate{{section in toc}}{{{}}}", entry(rgb(text), false));
            out.push_str("\\tableofcontents\n");
        }
    }
    out
}

/// LaTeX text typed by the user, with each `%`, `#` and `&` not already escaped escaped, so that
/// it cannot comment out or break the line it goes in.
fn latex_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev = ' ';
    for c in text.chars() {
        if matches!(c, '%' | '#' | '&') && prev != '\\' {
            out.push('\\');
        }
        out.push(c);
        prev = c;
    }
    out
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
pub(crate) fn as_png(bytes: &[u8]) -> Option<Vec<u8>> {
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
    let minor = doc.masters.first().map(|m| m.theme.fonts.minor.latin.clone()).unwrap_or_default();
    // The slides' own preamble, so the export sets the deck's LaTeX as they show it.
    let preamble = deckcraft_tex::preamble(doc);
    // A deck preamble that sets its own typefaces keeps them.
    let body_font = (!preamble.contains("fontspec")).then_some(minor);
    let mut out = Writer {
        doc,
        stem,
        files: Vec::new(),
        by_media: Vec::new(),
        adjusted: Vec::new(),
        notes: Vec::new(),
        slide: 0,
        plan: OverlayPlan::default(),
        backdrop: false,
        body_font,
        fonts: RefCell::new(Vec::new()),
        blocks: Vec::new(),
        block_title_size: None,
        footnotes: RefCell::new(Vec::new()),
        toc: None,
    };
    // The frames first: they gather the typefaces and backdrops the preamble defines.
    let mut frames = String::new();
    let mut backdrops: Vec<(String, String)> = Vec::new();
    let mut references_written = false;
    let mut section: Option<usize> = None;
    for (i, slide) in doc.slides.iter().enumerate() {
        if slide.hidden {
            let _ = writeln!(frames, "\n% Slide {} is hidden: left out.", i + 1);
            continue;
        }
        // The reference list: one frame that breaks over as many slides as it needs.
        let (tag, value) = super::cite::REFERENCES_TAG;
        if slide.tags.iter().any(|(k, v)| k == tag && v == value) {
            if !references_written {
                let _ = writeln!(frames, "\n% Slide {}: the reference list", i + 1);
                frames.push_str(&references_frame(doc));
                references_written = true;
            }
            continue;
        }
        // A section starts where its first slide shown is.
        let here = doc.sections.iter().position(|sec| sec.slides.contains(&slide.id));
        if here != section {
            section = here;
            if let Some(sec) = here.and_then(|n| doc.sections.get(n)).filter(|sec| super::outline::outlined(sec)) {
                let _ = writeln!(frames, "\n\\section{{{}}}", escape(sec.name.trim()));
            }
        }
        let _ = writeln!(frames, "\n% Slide {}", i + 1);
        // A LaTeX box with `&` (a TikZ matrix, a commutative diagram, an array) needs a fragile
        // frame: beamer reads a frame's body as an argument, which fixes `&`'s meaning too soon.
        let mut ampersand = false;
        deckcraft_model::walk(&slide.shapes, &mut |sh, _| {
            ampersand |= sh.text.as_ref().and_then(|t| t.latex.as_ref()).is_some_and(|l| l.source.contains('&'));
        });
        frames.push_str(if ampersand { "\\begin{frame}[plain,fragile]\n" } else { "\\begin{frame}[plain]\n" });
        out.slide = i;
        out.toc = super::outline::kind_of(slide);
        // The steps the slide show plays, written out (a `\pause` before a placed block would not
        // cover it): its overlays and its animations, as the show plays them.
        out.plan = steps_plan(doc, i);
        if !slide.animations.is_empty() {
            frames.push_str(
                "% Its animations are written as steps: what shows after each click (effects, durations and delays\n% have no beamer counterpart).\n",
            );
        }
        out.footnotes.borrow_mut().clear();
        frame(&mut frames, &mut out, &mut backdrops, slide);
        // The slide's footnotes at the frame's foot, numbered as its marks are.
        for (n, text) in out.footnotes.borrow().iter().enumerate() {
            let _ = writeln!(frames, "\\footnotetext[{}]{{{text}}}", n + 1);
        }
        // Beamer makes as many steps as its specifications name; a last step where something only
        // leaves names none, so the slide's step count is named once.
        if out.plan.steps > 1 {
            let _ = writeln!(frames, "\\only<{}>{{}}% the slide's last step", out.plan.steps);
        }
        let speaker = slide.notes.paragraphs.iter().map(Paragraph::text).collect::<Vec<_>>().join("\n").trim().to_owned();
        if !speaker.is_empty() {
            let _ = writeln!(frames, "\\note{{{}}}", escape(&speaker).replace('\n', "\\par "));
        }
        frames.push_str("\\end{frame}\n");
    }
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
    if let Some(body) = &out.body_font {
        let others = out.fonts.borrow();
        if !deckcraft_tex::fonts::is_latin_modern(body) || !others.is_empty() {
            tex.push_str(&deckcraft_tex::fonts::preamble(body, &others));
        }
        // Beamer sets text in sans serif: a deck in Latin Modern Roman asks for the serif.
        if body.to_ascii_lowercase().starts_with("latin modern roman") {
            tex.push_str("\\usefonttheme{serif}\n");
        }
    }
    tex.push_str("\\usepackage[absolute,overlay]{textpos}\n\\usepackage{tikz}\n\\usetikzlibrary{arrows.meta,fadings}\n");
    let mut charts = false;
    for sl in &doc.slides {
        deckcraft_model::walk(&sl.shapes, &mut |sh, _| charts |= matches!(sh.kind, ShapeKind::Chart(_)));
    }
    if charts {
        tex.push_str("\\usepackage{pgfplots}\n\\pgfplotsset{compat=1.18}\n");
    }
    // What the LaTeX boxes use beyond that: pgfplots for a plot, and the packages a box asks for.
    let sources: Vec<String> = deckcraft_tex::boxes(doc).into_iter().map(|b| b.source).collect();
    let extra = deckcraft_tex::document::extra_packages(&tex, sources.iter().map(String::as_str));
    if !extra.is_empty() {
        tex.push_str(&extra);
        tex.push('\n');
    }
    // Citations: natbib, bracketed as the slides show them (numbers when they are numbered).
    if !deckcraft_model::bib::cited_keys(doc).is_empty() {
        let numeric = doc.latex.as_ref().is_some_and(|l| l.cite_style == deckcraft_model::bib::CiteStyle::Numeric);
        let _ = writeln!(tex, "\\usepackage[square{}]{{natbib}}", if numeric { ",numbers" } else { "" });
        // The cited entries as BibTeX too, for a `\bibliography{…}` in place of the list written here.
        let entries: Vec<String> = doc.latex.iter().flat_map(|l| l.references.iter().map(deckcraft_model::bib::BibEntry::to_bibtex)).collect();
        out.files.push((format!("{stem}.bib"), entries.join("\n").into_bytes()));
    }
    tex.push_str("\\setlength{\\parindent}{0pt}\n");
    // Lists spaced as the slide spaces them: no room of LaTeX's own around or between items (each
    // list sets the space between its items). Called in the exported text only, so lists written
    // in the document later keep beamer's spacing.
    tex.push_str(concat!(
        "\\makeatletter\n\\newcommand\\dctightlists{%\n",
        "  \\def\\@listi{\\leftmargin\\leftmargini\\topsep\\z@\\partopsep\\z@\\parsep\\z@\\itemsep\\z@}\\let\\@listI\\@listi%\n",
        "  \\def\\@listii{\\leftmargin\\leftmarginii\\topsep\\z@\\partopsep\\z@\\parsep\\z@\\itemsep\\z@}%\n",
        "  \\def\\@listiii{\\leftmargin\\leftmarginiii\\topsep\\z@\\partopsep\\z@\\parsep\\z@\\itemsep\\z@}}\n",
        "\\makeatother\n"
    ));
    tex.push_str(&blocks_preamble(&out.blocks, out.block_title_size));
    if doc.slides.iter().any(|sl| !deckcraft_model::footnote::of_slide(sl).is_empty()) {
        let size = deckcraft_model::footnote::SIZE;
        let _ = writeln!(tex, "\\setbeamerfont{{footnote}}{{size=\\fontsize{{{}}}{{{}}}\\selectfont}}", round(size), round(size * 1.2));
    }
    for (i, (body, label)) in backdrops.iter().enumerate() {
        let _ = writeln!(tex, "% What shows behind the slides of {label}: change it here for all of them.");
        let _ = write!(tex, "\\newcommand{{\\dcbackdrop{}}}{{%\n{body}}}\n", deckcraft_tex::fonts::letters(i));
    }
    tex.push_str("\\begin{document}\n");
    tex.push_str(&frames);
    tex.push_str("\\end{document}\n");
    TexExport { tex, files: out.files, notes: out.notes }
}

/// A slide's background and shapes, in z-order (reading order for overlays): its own background,
/// then the layout's macro (`backdrops`: (body, what it is for)), then its shapes.
fn frame(tex: &mut String, out: &mut Writer, backdrops: &mut Vec<(String, String)>, slide: &Slide) {
    let Some(ctx) = Ctx::for_slide(out.doc, slide) else { return };
    if slide.background.is_some() {
        tex.push_str(&background_tex(out, &ctx, Some(slide)));
    }
    let body = backdrop_tex(out, &ctx, slide);
    if !body.is_empty() {
        let i = backdrops.iter().position(|(b, _)| *b == body).unwrap_or_else(|| {
            let label = match ctx.layout {
                Some(l) if !l.name.is_empty() => format!("layout “{}”", l.name.replace('\n', " ")),
                _ => "its layout".to_owned(),
            };
            let label = if slide.background.is_some() { format!("{label} with their own background") } else { label };
            backdrops.push((body, label));
            backdrops.len() - 1
        });
        let _ = writeln!(tex, "\\dcbackdrop{}", deckcraft_tex::fonts::letters(i));
    }
    navigation_tex(tex, out, &ctx, slide);
    for shape in &slide.shapes {
        let x = resolve::xfrm(&ctx, shape);
        shape_tex(tex, out, &ctx, shape, (x.x, x.y, x.w, x.h));
    }
}

/// The navigation `slide` shows from its master and layout ([`nav`]), filled in for it: it
/// changes from slide to slide, so it is written in each frame, not in the layout's macro.
fn navigation_tex(tex: &mut String, out: &mut Writer, ctx: &Ctx, slide: &Slide) {
    let (show_layout, show_master) = resolve::show_master_shapes(slide, ctx.layout);
    let mctx = Ctx::for_master(out.doc, ctx.master);
    let mut shapes: Vec<(&Ctx, &Shape)> = Vec::new();
    if show_master {
        shapes.extend(ctx.master.shapes.iter().map(|s| (&mctx, s)));
    }
    let lctx = ctx.layout.map(|l| Ctx::for_layout(out.doc, ctx.master, l));
    if show_layout && let (Some(l), Some(lctx)) = (ctx.layout, lctx.as_ref()) {
        shapes.extend(l.shapes.iter().map(|s| (lctx, s)));
    }
    let plan = std::mem::take(&mut out.plan);
    out.backdrop = true;
    for (c, s) in shapes {
        if let Some(shape) = nav::on_slide(out.doc, slide, s) {
            let x = resolve::xfrm(c, &shape);
            shape_tex(tex, out, c, &shape, (x.x, x.y, x.w, x.h));
        }
    }
    out.backdrop = false;
    out.plan = plan;
}

/// The background `slide` shows (its own, else its layout's or master's when `slide` is `None`),
/// as a block over the whole page; empty for a plain white one.
fn background_tex(out: &mut Writer, ctx: &Ctx, slide: Option<&Slide>) -> String {
    let (fill, ph) = resolve::background(ctx, slide);
    let (w, h) = (out.doc.slide_size.width, out.doc.slide_size.height);
    let drawing = match &fill {
        deckcraft_model::style::Fill::Picture(p) => match out.picture(p.media) {
            Some(file) => format!("\\includegraphics[width={},height={}]{{{file}}}\n", bp(w), bp(h)),
            None => {
                out.note("a background picture in a format LaTeX cannot include".to_owned());
                return String::new();
            }
        },
        _ => {
            let name = format!("dcbgfade{}", if slide.is_some() { out.slide + 1 } else { 0 });
            match super::tikz::background(ctx, &fill, ph, w, h, &name) {
                Some(d) => d,
                None => return String::new(),
            }
        }
    };
    format!("% background\n\\begin{{textblock*}}{{{}}}(0bp,0bp)\n{drawing}\\end{{textblock*}}\n", bp(w))
}

/// What shows behind `slide`'s shapes from its layout and master: the inherited background
/// (when the slide has none of its own) and the graphics that are not placeholders.
fn backdrop_tex(out: &mut Writer, ctx: &Ctx, slide: &Slide) -> String {
    let mut tex = String::new();
    if slide.background.is_none() {
        tex.push_str(&background_tex(out, ctx, None));
    }
    // Their shape ids are their own: the slide's overlays do not apply to them.
    let plan = std::mem::take(&mut out.plan);
    out.backdrop = true;
    let (show_layout, show_master) = resolve::show_master_shapes(slide, ctx.layout);
    if show_master {
        let mctx = Ctx::for_master(out.doc, ctx.master);
        for s in ctx.master.shapes.iter().filter(|s| s.ph.is_none() && nav::kind(s).is_none()) {
            let x = resolve::xfrm(&mctx, s);
            shape_tex(&mut tex, out, &mctx, s, (x.x, x.y, x.w, x.h));
        }
    }
    if show_layout && let Some(l) = ctx.layout {
        let lctx = Ctx::for_layout(out.doc, ctx.master, l);
        for s in l.shapes.iter().filter(|s| s.ph.is_none() && nav::kind(s).is_none()) {
            let x = resolve::xfrm(&lctx, s);
            shape_tex(&mut tex, out, &lctx, s, (x.x, x.y, x.w, x.h));
        }
    }
    out.backdrop = false;
    out.plan = plan;
    tex
}

/// A shape at (x, y, w, h) on the slide.
fn shape_tex(tex: &mut String, out: &mut Writer, ctx: &Ctx, shape: &Shape, (x, y, w, h): (f64, f64, f64, f64)) {
    // A shape hidden in the selection pane is not drawn on the slide.
    if shape.hidden {
        return;
    }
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
        ShapeKind::Picture { fill } => match out.adjusted_picture(ctx, fill) {
            Some(file) => picture_tex(&file, w, h, fill, shape.xfrm.unwrap_or_default()),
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
        ShapeKind::Table(t) => match super::block::kind_of(shape) {
            Some(kind) => block_tex(out, ctx, t, kind),
            None => table_tex(out, ctx, shape, t),
        },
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
                // At the box's own size, as the slide sets it (its `\\usepackage` lines are in the preamble).
                Some(t) if t.latex.is_some() => t
                    .latex
                    .as_ref()
                    .map(|l| {
                        let size = l.size();
                        let source = deckcraft_tex::document::without_packages(&l.source);
                        format!("{{\\fontsize{{{}}}{{{}}}\\selectfont\n{}\n}}\n", round(size), round(size * 1.2), source.trim_end())
                    })
                    .unwrap_or_default(),
                Some(t) if !t.is_empty() => {
                    let lines = line_metrics(ctx, shape, t, (w, h));
                    text_tex(out, ctx, shape, t, Some(&lines))
                }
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
    let (mut open, mut close) = wrap(out.steps(shape.id, None).as_deref(), false, out.alert(shape.id, None).as_deref());
    // Text the shape centres or sets at its bottom: a box as tall as its text area.
    let anchor = match b.anchor {
        Some(deckcraft_model::text::Anchor::Middle) => Some("c"),
        Some(deckcraft_model::text::Anchor::Bottom) => Some("b"),
        _ => None,
    };
    // Text in a turned shape turns with it: its text area, as tall as on the slide, in a node
    // turned about the shape's centre (DrawingML turns clockwise, TikZ anticlockwise).
    let rot = shape.xfrm.map_or(0.0, |x| x.rot).rem_euclid(360.0);
    if matches!(shape.kind, ShapeKind::Shape | ShapeKind::Connector { .. })
        && rot > 0.01
        && rot < 359.99
        && shape.text.as_ref().is_some_and(|t| !t.is_empty())
    {
        let bb = b.inset_b.unwrap_or(3.6);
        let tall = (h - t - bb).max(1.0);
        // The text area's centre, turned with the shape (y down).
        let (dx, dy) = ((l - r) / 2.0, (t - bb) / 2.0);
        let (sin, cos) = rot.to_radians().sin_cos();
        let (cx, cy) = (x + w / 2.0 + dx * cos - dy * sin, y + h / 2.0 + dx * sin + dy * cos);
        let _ = writeln!(tex, "\\begin{{textblock*}}{{0bp}}({},{})", bp(cx), bp(cy));
        tex.push_str(&open);
        let _ = writeln!(
            tex,
            "\\begin{{tikzpicture}}[overlay]\n\\node[rotate={}, inner sep=0pt, outer sep=0pt, anchor=center] at (0,0) {{\\begin{{minipage}}[t][{}][{}]{{{}}}",
            round(-rot),
            bp(tall),
            anchor.unwrap_or("t"),
            bp(bw)
        );
        tex.push_str(&body);
        tex.push_str("\\vspace{0pt}\n\\end{minipage}};\n\\end{tikzpicture}\n");
        tex.push_str(&close);
        tex.push_str("\\end{textblock*}\n");
        return;
    }
    // (`textblock*` takes lengths: its width and where its top-left corner goes on the page.)
    let _ = writeln!(tex, "\\begin{{textblock*}}{{{}}}({},{})", bp(bw), bp(bx), bp(by));
    if let Some(pos) = anchor.filter(|_| matches!(shape.kind, ShapeKind::Shape | ShapeKind::Connector { .. }))
        && shape.text.as_ref().is_some_and(|t| !t.is_empty())
    {
        let tall = (h - t - b.inset_b.unwrap_or(3.6)).max(1.0);
        open.push_str(&format!("\\begin{{minipage}}[t][{}][{pos}]{{{}}}\n", bp(tall), bp(bw)));
        // (Ending on glue counts the last line's depth in the box's height: otherwise it hangs
        // under the box, and text set at the bottom sits a descent too low.)
        close.insert_str(0, "\\vspace{0pt}\n\\end{minipage}\n");
    }
    tex.push_str(&open);
    tex.push_str(&body);
    tex.push_str(&close);
    tex.push_str("\\end{textblock*}\n");
}

/// Picture `file` in a `w`×`h` box as the slide shows it: cropped (`fill.crop`: the left, top,
/// right and bottom shares of the image cut off, negative ones padding), rotated and flipped with
/// its shape, and see-through. A cropped picture stays the whole file: TikZ draws it larger, shifted,
/// behind a clip as large as the box, so the crop can be changed in the source.
fn picture_tex(file: &str, w: f64, h: f64, fill: &deckcraft_model::style::PictureFill, x: deckcraft_geom::Xfrm) -> String {
    let [l, t, r, b] = fill.crop.map(|v| if v.is_finite() { v } else { 0.0 });
    let (kept_w, kept_h) = (1.0 - l - r, 1.0 - t - b);
    let cropped = [l, t, r, b].iter().any(|v| v.abs() > 1e-6) && kept_w > 1e-3 && kept_h > 1e-3;
    let turned = x.rot.rem_euclid(360.0).abs() > 1e-6 || x.flip_h || x.flip_v;
    let alpha = fill.alpha.filter(|a| a.is_finite() && *a < 0.999).map(|a| a.max(0.0));
    // The page shown of a PDF with several (a PDF opened as slides), counted from 1 in LaTeX.
    let page = match fill.page {
        Some(p) if file.to_ascii_lowercase().ends_with(".pdf") => format!(",page={}", u64::from(p) + 1),
        _ => String::new(),
    };
    if !cropped && !turned && alpha.is_none() {
        return format!("\\includegraphics[width={},height={}{page}]{{{file}}}\n", bp(w), bp(h));
    }
    // The whole image's size and place, so that its kept part fills the box.
    let (iw, ih) = if cropped { (w / kept_w, h / kept_h) } else { (w, h) };
    let (ox, oy) = if cropped { (-l * iw, -t * ih) } else { (0.0, 0.0) };
    let mut out = String::new();
    if cropped {
        let pct = |v: f64| round(v * 100.0);
        let _ = writeln!(out, "% cropped: left {}%, top {}%, right {}%, bottom {}%", pct(l), pct(t), pct(r), pct(b));
    }
    let _ = writeln!(out, "\\begin{{tikzpicture}}[x=1bp,y=-1bp]");
    let _ = writeln!(out, "\\useasboundingbox (0,0) rectangle ({},{});", round(w), round(h));
    // Turned about the box's centre: DrawingML turns clockwise; TikZ's y points up.
    let mut scope = Vec::new();
    if x.rot.rem_euclid(360.0).abs() > 1e-6 {
        scope.push(format!("rotate around={{{}:({},{})}}", round(-x.rot), round(w / 2.0), round(h / 2.0)));
    }
    if x.flip_h || x.flip_v {
        let (sx, sy) = (if x.flip_h { -1 } else { 1 }, if x.flip_v { -1 } else { 1 });
        let (cx, cy) = (round(w / 2.0), round(h / 2.0));
        scope.push(format!("shift={{({cx},{cy})}}, xscale={sx}, yscale={sy}, shift={{(-{cx},-{cy})}}"));
    }
    if let Some(a) = alpha {
        scope.push(format!("transparency group, opacity={}", round(a)));
    }
    if scope.is_empty() {
        out.push_str("\\begin{scope}\n");
    } else {
        let _ = writeln!(out, "\\begin{{scope}}[{}]", scope.join(", "));
    }
    if cropped {
        let _ = writeln!(out, "\\clip (0,0) rectangle ({},{});", round(w), round(h));
    }
    let _ = writeln!(
        out,
        "\\node[anchor=north west, inner sep=0pt, outer sep=0pt, transform shape] at ({},{}) {{\\includegraphics[width={},height={}{page}]{{{file}}}}};",
        round(ox),
        round(oy),
        bp(iw),
        bp(ih)
    );
    out.push_str("\\end{scope}\n\\end{tikzpicture}\n");
    out
}

fn round(v: f64) -> String {
    // (+ 0.0 turns a negative zero into 0, which `-0` would otherwise print.)
    format!("{}", (v * 100.0).round() / 100.0 + 0.0)
}

/// DeckCraft's drawing of shape `shape` (a chart) on the slide being written, as a PNG file.
fn chart_picture(out: &mut Writer, shape: &Shape) -> Option<String> {
    // (A layout's or master's chart is not the slide's to draw.)
    if out.backdrop {
        return None;
    }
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
/// A block (`kind`: its key, title and environment) as beamer's environment: the title from the
/// first row, the body from the second; its colours are noted for the preamble.
fn block_tex(out: &mut Writer, ctx: &Ctx, t: &deckcraft_model::table::Table, (_, label, env): (&str, &str, &'static str)) -> String {
    let (_, cells) = deckcraft_render::table_cells(ctx, t, &deckcraft_text::NoFields);
    let colour = |i: usize| {
        cells.get(i).and_then(|c| c.fill.as_ref()).and_then(|(f, ph)| match f {
            deckcraft_model::Fill::Solid { color } => Some(ctx.color(color, *ph)),
            _ => None,
        })
    };
    if !out.blocks.iter().any(|(e, ..)| *e == env)
        && let (Some(title), Some(body)) = (colour(0), colour(1))
    {
        out.blocks.push((env, title, body));
    }
    // The title's size, as the slide sets it.
    if out.block_title_size.is_none() {
        out.block_title_size = cells.first().and_then(|c| c.body.paragraphs.first()).and_then(|p| p.runs.first()).and_then(|r| r.props.size);
    }
    // The title's text, its equations as LaTeX.
    let title: String = cells
        .first()
        .map(|c| {
            c.body
                .paragraphs
                .iter()
                .map(|p| {
                    p.runs
                        .iter()
                        .map(|r| match &r.kind {
                            RunKind::Equation { latex, .. } => format!("${}$", latex.trim()),
                            _ => escape(r.content()),
                        })
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    let body = cells.get(1).map(|c| text_tex(out, ctx, &Shape::table_cell(c.body.clone()), &c.body, None)).unwrap_or_default();
    // The body as tall as the slide draws it (what is placed over it, such as a picture or text
    // shown step by step, sits in that room), less the block's own padding.
    let tall = t.rows.get(1).map_or(0.0, |r| r.height) - 8.0;
    let body = if tall > 12.0 { format!("\\begin{{minipage}}[t][{}][t]{{\\linewidth}}\n{body}\\end{{minipage}}\n", bp(tall)) } else { body };
    match env {
        "block" | "alertblock" | "exampleblock" => format!("\\begin{{{env}}}{{{title}}}\n{body}\\end{{{env}}}\n"),
        _ => {
            // A theorem's own word is beamer's: what follows it (without parentheses) is its note.
            let note =
                title.trim().strip_prefix(label).unwrap_or(title.trim()).trim().trim_start_matches('(').trim_end_matches(')').trim().to_owned();
            let opt = if note.is_empty() { String::new() } else { format!("[{note}]") };
            format!("\\begin{{{env}}}{opt}\n{body}\\end{{{env}}}\n")
        }
    }
}

/// Beamer's block colours as the slides' blocks have them, and the theorem environments beamer
/// does not define.
fn blocks_preamble(blocks: &[(&'static str, deckcraft_model::Rgba, deckcraft_model::Rgba)], title_size: Option<f64>) -> String {
    let mut out = String::new();
    let rgb = |c: &deckcraft_model::Rgba| format!("{{rgb,255:red,{};green,{};blue,{}}}", c.r, c.g, c.b);
    for (env, title, body) in blocks {
        let suffix = match *env {
            "alertblock" => " alerted",
            "exampleblock" => " example",
            _ => "",
        };
        if !out.contains(&format!("{{block title{suffix}}}")) {
            let _ = writeln!(out, "\\setbeamercolor{{block title{suffix}}}{{bg={},fg=white}}", rgb(title));
            let _ = writeln!(out, "\\setbeamercolor{{block body{suffix}}}{{bg={},fg=black}}", rgb(body));
        }
        if matches!(*env, "proposition" | "remark") && !out.contains(&format!("\\newtheorem{{{env}}}")) {
            let word = if *env == "proposition" { "Proposition" } else { "Remark" };
            let _ = writeln!(out, "\\newtheorem{{{env}}}[theorem]{{{word}}}");
        }
    }
    if !blocks.is_empty() {
        // Square, as the slides draw them; the title at the slides' size.
        let size = title_size.unwrap_or(16.0);
        out.insert_str(
            0,
            &format!("% Blocks as the slides colour them.\n\\setbeamertemplate{{blocks}}[default]\n\\setbeamerfont{{block title}}{{size=\\fontsize{{{}}}{{{}}}\\selectfont,series=\\bfseries}}\n", round(size), round(size * 1.2)),
        );
    }
    out
}

/// A table as the slide shows it (TikZ): fills, borders and each cell's text in its place.
fn table_tex(out: &Writer, ctx: &Ctx, shape: &Shape, t: &deckcraft_model::table::Table) -> String {
    let (backgrounds, cells) = deckcraft_render::table_cells(ctx, t, &deckcraft_text::NoFields);
    let text: Vec<_> = cells
        .iter()
        .map(|c| {
            if c.body.is_empty() {
                return None;
            }
            let cell = Shape::table_cell(c.body.clone());
            let b = &c.body.body;
            Some(super::tikz::TableText {
                latex: text_tex(out, ctx, &cell, &c.body, None),
                anchor: b.anchor,
                margins: [b.inset_l.unwrap_or(7.2), b.inset_r.unwrap_or(7.2), b.inset_t.unwrap_or(3.6), b.inset_b.unwrap_or(3.6)],
            })
        })
        .collect();
    super::tikz::table(ctx, &backgrounds, &cells, &text, &format!("dcfade{}", shape.id.0))
}

/// The list a paragraph is an item of: `itemize`, `enumerate` or none.
/// A list marker as LaTeX any font sets: the usual geometric ones drawn with TikZ (a square, circle,
/// diamond or triangle, filled or outlined) about as large as the character `bullet` shows at
/// `bullet_size` pt beside `size` pt text, in `colour`; dashes and arrows as text, any other
/// character as itself.
fn marker_tex(bullet: &str, size: f64, bullet_size: f64, colour: Option<deckcraft_model::Rgba>, ink: Option<deckcraft_geom::Rect>) -> String {
    // The shape's left edge, width, height and bottom above the baseline: the marker glyph's ink
    // where the slide's font is known, else a square centred a third of the text size up.
    let side = (bullet_size * 0.42).max(1.0);
    let (x, w, h, r) = ink.map_or((0.0, side, side, (size * 0.3 - side / 2.0).max(0.0)), |i| (i.x0, i.width(), i.height(), -i.y1));
    let s = w.min(h);
    let n = |v: f64| bp(v);
    let fill = colour.map_or_else(String::new, |c| format!("[fill={{rgb,255:red,{};green,{};blue,{}}}]", c.r, c.g, c.b));
    let draw = colour.map_or_else(
        || format!("[line width={}]", n(s * 0.12)),
        |c| format!("[draw={{rgb,255:red,{};green,{};blue,{}}},line width={}]", c.r, c.g, c.b, n(s * 0.12)),
    );
    let shape = match bullet {
        "■" | "▪" | "◼" | "◾" => Some(format!("\\fill{fill} ({},{}) rectangle ({},{});", n(x), n(r), n(x + w), n(r + h))),
        "□" | "▫" | "◻" | "◽" => {
            Some(format!("\\draw{draw} ({},{}) rectangle ({},{});", n(x + s * 0.06), n(r + s * 0.06), n(x + w - s * 0.06), n(r + h - s * 0.06)))
        }
        "•" | "●" | "⚫" => Some(format!("\\fill{fill} ({},{}) circle ({});", n(x + w / 2.0), n(r + h / 2.0), n(s / 2.0))),
        "○" | "◦" | "⚪" => Some(format!("\\draw{draw} ({},{}) circle ({});", n(x + w / 2.0), n(r + h / 2.0), n(s * 0.44))),
        "◆" | "♦" => Some(format!(
            "\\fill{fill} ({},{}) -- ({},{}) -- ({},{}) -- ({},{}) -- cycle;",
            n(x + w / 2.0),
            n(r),
            n(x + w),
            n(r + h / 2.0),
            n(x + w / 2.0),
            n(r + h),
            n(x),
            n(r + h / 2.0)
        )),
        "◇" => Some(format!(
            "\\draw{draw} ({},{}) -- ({},{}) -- ({},{}) -- ({},{}) -- cycle;",
            n(x + w / 2.0),
            n(r),
            n(x + w),
            n(r + h / 2.0),
            n(x + w / 2.0),
            n(r + h),
            n(x),
            n(r + h / 2.0)
        )),
        "►" | "▶" | "➢" | "‣" | "➤" | "▸" => {
            Some(format!("\\fill{fill} ({},{}) -- ({},{}) -- ({},{}) -- cycle;", n(x), n(r), n(x + w), n(r + h / 2.0), n(x), n(r + h)))
        }
        "✓" | "✔" => {
            Some(format!("\\draw{draw} ({},{}) -- ({},{}) -- ({},{});", n(x), n(r + h * 0.5), n(x + w * 0.38), n(r + h * 0.1), n(x + w), n(r + h)))
        }
        _ => None,
    };
    let text = |t: &str| colour.map_or_else(|| t.to_owned(), |c| format!("\\textcolor[RGB]{{{},{},{}}}{{{t}}}", c.r, c.g, c.b));
    match (shape, bullet) {
        // (From the marker's origin, so its side bearing stays.)
        (Some(path), _) if ink.is_some() => format!("\\tikz[baseline=0pt]{{\\path (0,0);{path}}}"),
        (Some(path), _) => format!("\\tikz[baseline=0pt]{{{path}}}"),
        (None, "–" | "—" | "-") => text("\\textendash"),
        (None, "→" | "⇒" | "➔" | "➜") => text(if bullet == "⇒" { "$\\Rightarrow$" } else { "$\\rightarrow$" }),
        (None, other) => text(&escape(other)),
    }
}

fn list_of(bullet: &Option<Bullet>) -> Option<&'static str> {
    match bullet {
        Some(Bullet::Char { .. } | Bullet::Picture { .. }) => Some("itemize"),
        Some(Bullet::AutoNum { .. }) => Some("enumerate"),
        Some(Bullet::None) | None => None,
    }
}

/// A text body: its paragraphs with their lists, sizes, alignment and overlays.
/// A paragraph's lines as DeckCraft lays them out: the first line's height above its baseline,
/// the last line's depth under it, the pitch from line to line, and its marker's ink (from the
/// marker's origin on the baseline, y down), as the slide's font draws it.
#[derive(Clone, Copy, Debug)]
struct Lines {
    up: f64,
    down: f64,
    pitch: f64,
    marker: Option<deckcraft_geom::Rect>,
}

/// Each paragraph's [`Lines`] in a `w`×`h` shape.
fn line_metrics(ctx: &Ctx, shape: &Shape, body: &TextBody, (w, h): (f64, f64)) -> Vec<Option<Lines>> {
    let rect = deckcraft_render::shape_geometry(shape, w, h).text_rect;
    let opts = deckcraft_text::Opts { rect, fields: &deckcraft_text::NoFields, prompt_color: None, no_shrink: false };
    let l = deckcraft_text::layout(ctx, shape, body, &opts);
    l.para_lines
        .iter()
        .enumerate()
        .map(|(pi, &(first, n))| {
            let (a, z) = (l.lines.get(first)?, l.lines.get(first + n.max(1) - 1)?);
            let (up, down, pitch) = (a.baseline - a.top, z.bottom - z.baseline, a.bottom - a.top);
            let marker = l.runs.iter().find(|r| r.para == pi && r.cells.is_empty() && !r.glyphs.is_empty()).and_then(marker_ink);
            (up.is_finite() && down.is_finite() && pitch > 0.0).then_some(Lines { up: up.max(0.0), down: down.max(0.0), pitch, marker })
        })
        .collect()
}

/// The ink of a marker's glyphs, from its origin on the baseline (y down).
fn marker_ink(run: &deckcraft_text::GlyphRun) -> Option<deckcraft_geom::Rect> {
    use deckcraft_geom::KurboShape as _;
    let db = deckcraft_fonts::FontDb::global();
    let k = run.size / run.face.upem.max(1.0);
    let &(_, ox, oy) = run.glyphs.first()?;
    let mut ink: Option<deckcraft_geom::Rect> = None;
    for &(gid, x, y) in &run.glyphs {
        let path = db.outline(&run.face, gid);
        if path.elements().is_empty() {
            continue;
        }
        let b = path.bounding_box();
        let r = deckcraft_geom::Rect::new(b.x0 * k + x - ox, b.y0 * k + y - oy, b.x1 * k + x - ox, b.y1 * k + y - oy);
        ink = Some(ink.map_or(r, |i| i.union(r)));
    }
    ink.filter(|r| r.width() > 0.1 && r.height() > 0.1 && r.x0.is_finite() && r.y0.is_finite())
}

/// A body's paragraphs. With `lines` (from [`line_metrics`]) each paragraph's lines stand as
/// DeckCraft draws them: struts give its first line DeckCraft's height and its last line its
/// depth, and its lines DeckCraft's pitch, so text set at a box's top or bottom lands where it
/// does on the slide rather than at its letters' own height.
fn text_tex(w: &Writer, ctx: &Ctx, shape: &Shape, body: &TextBody, lines: Option<&[Option<Lines>]>) -> String {
    if let Some(current) = w.toc
        && super::outline::is_list(shape)
    {
        return toc_tex(ctx, shape, body, current);
    }
    let mut out = String::new();
    if lines.is_some() {
        // Lines stand at the slide's pitch even where their letters are taller (exact spacing):
        // TeX keeps its baseline distance rather than adding a gap. And lines break only between
        // words, as on the slide: no hyphens.
        out.push_str("\\lineskip=0pt\\lineskiplimit=-\\maxdimen\\hyphenpenalty=10000\\exhyphenpenalty=10000\n");
    }
    // The lists open around the current paragraph: (environment, level).
    // (With the left margin of its items, and how far their markers hang in front of them.)
    let mut open: Vec<(&'static str, u8, f64, Option<f64>)> = Vec::new();
    let last = body.paragraphs.len().saturating_sub(1);
    // The first paragraph's space before and the last one's space after count only where the
    // body says so, as on the slide.
    let ends = resolve::body(ctx, shape).space_first_last == Some(true);
    let mut tight = false;
    // The slide's descent under the last paragraph written, for the next one's baseline.
    let mut prev_down: Option<f64> = None;
    for (i, p) in body.paragraphs.iter().enumerate() {
        let mut props = resolve::para(ctx, shape, p);
        // A displayed Office equation stands where its own justification puts it, as on the slide.
        if let Some(align) = deckcraft_text::display_math_align(p) {
            props.align = Some(align);
        }
        let metrics = lines.and_then(|l| l.get(i).copied().flatten());
        // An empty paragraph is no item: it ends the lists around it.
        let blank = p.runs.iter().all(|r| r.content().trim().is_empty());
        let list = if blank { None } else { list_of(&props.bullet) };
        // Close lists deeper than this paragraph, or of another kind at its level.
        while let Some(&(env, level, ..)) = open.last() {
            if level > p.level || (level == p.level && Some(env) != list) || list.is_none() {
                let _ = writeln!(out, "\\end{{{env}}}");
                open.pop();
            } else {
                break;
            }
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
        let text = runs_tex(w, ctx, shape, p, size, scale);
        let pitch = metrics.map_or(size * 1.2, |m| m.pitch);
        let sized = format!("\\fontsize{{{}}}{{{}}}\\selectfont ", round(size), round(pitch));
        let strut = metrics.map_or_else(String::new, |m| format!("\\rule[-{}]{{0pt}}{{{}}}", bp(m.down), bp(m.up + m.down)));
        // Each paragraph's first baseline stands where the slide has it: the slide's descent under
        // the paragraph above, then this one's height, whatever the letters' own. TeX puts it its
        // line pitch under the last one less the depth it records, so that depth is set to match.
        let meet = match (metrics, prev_down) {
            (Some(m), Some(down)) => {
                let shift = m.pitch - down - m.up;
                let sign = if shift < 0.0 { "-" } else { "+" };
                format!("\\prevdepth=\\dimexpr\\prevdepth{sign}{}\\relax\n", bp(shift.abs()))
            }
            // At the top: an empty line there, so the first baseline is this paragraph's height
            // under the top whatever its letters' height.
            (Some(m), None) => format!("\\hbox{{}}\\prevdepth=\\dimexpr\\prevdepth+{}\\relax\n", bp((m.pitch - m.up).max(0.0))),
            (None, _) => String::new(),
        };
        prev_down = metrics.map(|m| m.down);
        // PowerPoint's spacing around paragraphs: points, or a share of a line.
        let line = size * 1.2;
        let space = |sp: &Option<deckcraft_model::text::Spacing>| match sp {
            Some(deckcraft_model::text::Spacing::Pts(v)) => *v,
            Some(deckcraft_model::text::Spacing::Pct(f)) => f * line,
            None => 0.0,
        };
        let between = space(&props.space_before);
        let before = if i == 0 && !ends { 0.0 } else { between };
        let after = if i == last && !ends { 0.0 } else { space(&props.space_after) };
        // A list opens here; the space before its items, between them.
        if let Some(env) = list
            && open.last().is_none_or(|&(_, level, ..)| level < p.level)
        {
            // (A list starts after the space its first item has before it: none at the top of the
            // box, where `before` is 0 as on the slide.)
            if before > 0.05 {
                let _ = writeln!(out, "\\vspace{{{}}}", bp(before));
            }
            if lines.is_some() && !tight {
                out.push_str("\\dctightlists\n");
                tight = true;
            }
            // Items indented as on the slide: their text at the paragraph's margin (from the
            // enclosing list's), a marker where the slide draws it, hanging in front.
            let margin = props.margin_left.unwrap_or(0.0).max(0.0);
            let depth = open.len() + 1;
            let roman = ["i", "ii", "iii", "iv", "v", "vi"].get(depth - 1);
            if let (Some(_), Some(r)) = (lines, roman) {
                let parent = open.last().map_or(0.0, |o| o.2);
                let _ = writeln!(out, "\\setlength{{\\leftmargin{r}}}{{{}}}", bp((margin - parent).max(0.0)));
            }
            let _ = writeln!(out, "\\begin{{{env}}}");
            if between > 0.05 {
                let _ = writeln!(out, "\\setlength{{\\itemsep}}{{{}}}", bp(between));
            }
            let hang = margin - (margin + props.indent.unwrap_or(0.0)).max(0.0);
            let hang = (lines.is_some() && roman.is_some() && env == "itemize" && hang > 0.5).then_some(hang);
            if let Some(h) = hang {
                let _ = writeln!(out, "\\setlength{{\\labelwidth}}{{{}}}\\setlength{{\\labelsep}}{{0pt}}", bp(h));
            }
            open.push((env, p.level, margin, hang));
        }
        if before > 0.05 && list.is_none() {
            let _ = writeln!(out, "\\vspace{{{}}}", bp(before));
        }
        // An empty paragraph is an empty line, as tall as its text would be.
        if blank {
            let empty = if strut.is_empty() { "\\mbox{}" } else { strut.as_str() };
            let _ = writeln!(out, "{meet}{{{sized}{empty}\\par}}");
            continue;
        }
        // Ragged as on the slide: left-aligned text is not justified (justified text is).
        let align = match props.align {
            Some(Align::Center) => "\\centering ",
            Some(Align::Right) => "\\raggedleft ",
            Some(Align::Justify | Align::JustLow | Align::Distributed | Align::ThaiDistributed) => "",
            Some(Align::Left) | None => "\\raggedright ",
        };
        let text = dimmed_line(w, shape.id, pi, text);
        if list.is_some() {
            // An item's steps go on `\item<…>` (an \only around its text when it takes no room).
            let item_spec = if only { None } else { steps.clone() };
            // The paragraph's own bullet character; numbered lists keep LaTeX's numbers.
            let label = item_label(ctx, &props, size, metrics.and_then(|m| m.marker), open.last().and_then(|o| o.3));
            let item = item_spec.map_or_else(|| format!("\\item{label} "), |s| format!("\\item{}{label} ", spec(&s)));
            let (o, c) = wrap(if only { steps.as_deref() } else { None }, only, alert.as_deref());
            // (The item ends inside its size, so its lines keep their pitch.)
            let _ = writeln!(out, "{meet}{item}{o}{{{sized}{align}{strut}{text}{strut}\\par}}{}", c.trim_end());
        } else {
            let (o, c) = wrap(steps.as_deref(), only, alert.as_deref());
            let _ = writeln!(out, "{meet}{o}{{{sized}{align}{strut}{text}{strut}\\par}}{}", c.trim_end());
            if after > 0.05 {
                let _ = writeln!(out, "\\vspace{{{}}}", bp(after));
            }
        }
    }
    while let Some((env, ..)) = open.pop() {
        let _ = writeln!(out, "\\end{{{env}}}");
    }
    out
}

/// A code line dimmed on some steps ([`deckcraft_model::overlay::CODE_STEPS_TAG`]): covered (shown
/// faint, as beamer's transparent covering draws it) on those steps; the covering style is set for
/// this line alone.
fn dimmed_line(w: &Writer, shape: deckcraft_model::ShapeId, pi: usize, text: String) -> String {
    match w.undimmed(shape, Some(pi)) {
        Some(on) => format!("{{\\setbeamercovered{{transparent=70}}\\uncover{}{{{text}}}}}", spec(&on)),
        None => text,
    }
}

/// An item's label: the paragraph's own marker character drawn as the slide draws it (`ink`),
/// set from its start in a box as wide as the hang when the list has one; empty for numbered
/// lists, which keep LaTeX's numbers.
fn item_label(ctx: &Ctx, props: &deckcraft_model::text::ParaProps, size: f64, ink: Option<deckcraft_geom::Rect>, hang: Option<f64>) -> String {
    let Some(Bullet::Char { char }) = &props.bullet else { return String::new() };
    let colour = props.bullet_color.as_ref().map(|c| ctx.color(c, None));
    let side = props.bullet_size_points.unwrap_or(size * props.bullet_size.unwrap_or(1.0));
    // (In braces: TikZ's own brackets would end `\\item[…]`.)
    let marker = marker_tex(char, size, side, colour, ink);
    match hang {
        Some(h) => format!("[{{\\makebox[{}][l]{{{marker}}}}}]", bp(h)),
        None => format!("[{{{marker}}}]"),
    }
}

/// `p`'s index in `body`.
fn out_index(body: &TextBody, p: &Paragraph) -> usize {
    body.paragraphs.iter().position(|q| std::ptr::eq(q, p)).unwrap_or(0)
}

/// A paragraph's runs: text with its weight, slant, underline and colour; equations; references.
fn runs_tex(w: &Writer, ctx: &Ctx, shape: &Shape, p: &Paragraph, para_size: f64, scale: f64) -> String {
    let mut out = String::new();
    // The paragraph's typeface (its first text or field run's) is switched to once, at its start.
    let family = |props: &deckcraft_model::text::RunProps| resolve::font_family(ctx, props);
    let para_family = p
        .runs
        .iter()
        .find(|r| matches!(r.kind, RunKind::Text | RunKind::Field { .. }) && !r.content().trim().is_empty())
        .map(|r| family(&resolve::run(ctx, shape, p, &r.props)))
        .unwrap_or_default();
    if let Some(switch) = w.font_switch(&para_family) {
        let _ = write!(out, "{switch} ");
    }
    // An equation in its line, at its own size with that size's line spacing: the paragraph's
    // pitch (as tall as its tallest line) would part the rows of a matrix or an array.
    // (TeX's own line gaps inside it, so the rows of an array keep apart.)
    let sized = |size: f64, math: &str| {
        format!("{{\\fontsize{{{}}}{{{}}}\\selectfont\\lineskip=1pt\\lineskiplimit=0pt {math}}}", round(size), round(size * 1.2))
    };
    let run_size = |r: &deckcraft_model::text::Run| resolve::run(ctx, shape, p, &r.props).size.map_or(para_size, |s| s * scale);
    for r in &p.runs {
        match &r.kind {
            RunKind::Equation { latex, display, numbered } => {
                let latex = latex.trim();
                if *display && (*numbered || latex.contains("\\label")) {
                    let _ = write!(out, "\\begin{{equation}}\n{latex}\n\\end{{equation}}");
                } else if *display {
                    // In its line, as the slide shows it (a displayed equation's paragraph is centred).
                    out.push_str(&sized(run_size(r), &format!("$\\displaystyle {latex}$")));
                } else {
                    out.push_str(&sized(run_size(r), &format!("${latex}$")));
                }
            }
            RunKind::Ref { label, paren } => {
                let _ = write!(out, "\\{}{{{label}}}", if *paren { "eqref" } else { "ref" });
            }
            // A footnote's number here, its text at the frame's foot (`\\footnote` in a placed
            // block would set it at the block's foot).
            RunKind::Footnote { text } => {
                let mut notes = w.footnotes.borrow_mut();
                // Its text is LaTeX, as typed in `\\footnote{…}`; a bare %, # or & is escaped.
                notes.push(latex_text(text));
                let _ = write!(out, "\\footnotemark[{}]", notes.len());
            }
            RunKind::Cite { keys, textual } => {
                let _ = write!(out, "\\cite{}{{{}}}", if *textual { "t" } else { "p" }, keys.join(","));
            }
            // (An Office equation at the size its own runs name, as on the slide.)
            RunKind::Math { omml } => match deckcraft_text::omml_to_latex(omml) {
                Some((latex, true)) => {
                    let size = deckcraft_text::omml_size(omml).map_or_else(|| run_size(r), |s| s * scale);
                    out.push_str(&sized(size, &format!("$\\displaystyle {latex}$")));
                }
                Some((latex, false)) => {
                    let size = deckcraft_text::omml_size(omml).map_or_else(|| run_size(r), |s| s * scale);
                    out.push_str(&sized(size, &format!("${latex}$")));
                }
                None => out.push_str("% (an equation that could not be converted)\n"),
            },
            _ => {
                let text = r.content();
                if text.is_empty() {
                    continue;
                }
                let props = resolve::run(ctx, shape, p, &r.props);
                let mut s = match &r.kind {
                    RunKind::Field { field } => field_tex(w.doc, field).unwrap_or_else(|| escape(text)),
                    // Code keeps every space, its indentation included (TeX would fold them).
                    _ if super::code::language_of(shape).is_some() => escape(text).replace(' ', "\\ "),
                    _ => escape(text),
                };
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
                // A run in another typeface than its paragraph's (`\\rmfamily`: the body text's).
                let own = family(&props);
                if w.body_font.is_some() && !own.eq_ignore_ascii_case(&para_family) {
                    let switch = w.font_switch(&own).unwrap_or_else(|| "\\rmfamily".to_owned());
                    s = format!("{{{switch} {s}}}");
                }
                out.push_str(&s);
            }
        }
    }
    out
}

/// Field `kind` as LaTeX: the frame's number and section from beamer (so a field behind every
/// slide is right on each), the deck's own values for the others; `None` keeps its saved text.
fn field_tex(doc: &Presentation, kind: &str) -> Option<String> {
    match kind {
        "slidenum" if doc.first_slide_number == 1 => Some("\\insertframenumber".to_owned()),
        "slidenum" => Some(format!("\\number\\numexpr\\insertframenumber+{}\\relax", i64::from(doc.first_slide_number) - 1)),
        "decktex.section" => Some("\\insertsection".to_owned()),
        _ => deckcraft_model::nav::field(doc, 0, kind).map(|v| escape(&v)),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{beamer, escape, marker_tex};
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
        // From step 3, the slide's last: `3` and `3-` are the same.
        assert!(tex.contains("\\alert<3>{") || tex.contains("\\alert<3->{"));
        assert!(tex.contains("\\begin{textblock*}"));
    }

    #[test]
    fn paragraphs_keep_the_slides_line_heights_and_spacing() {
        let mut s = Session::with_new();
        s.execute("insert.textBox", &json!({"rect": [40, 60, 400, 300]})).unwrap();
        s.execute("text.insert", &json!({"text": "Small\nLarge"})).unwrap();
        s.execute("text.select", &json!({"anchor": [0, 0], "caret": [1, 5]})).unwrap();
        s.execute("format.paragraph", &json!({"spaceBefore": 12})).unwrap();
        s.execute("text.select", &json!({"anchor": [0, 0], "caret": [0, 5]})).unwrap();
        s.execute("format.size", &json!({"size": 20})).unwrap();
        s.execute("text.select", &json!({"anchor": [1, 0], "caret": [1, 5]})).unwrap();
        s.execute("format.size", &json!({"size": 40})).unwrap();
        let tex = beamer(&s.doc().unwrap().doc, "deck").tex;
        let num = |t: &str, open: &str| -> f64 {
            let at = t.find(open).map(|i| i + open.len()).unwrap();
            t[at..].split(['b', '}']).next().unwrap().parse().unwrap()
        };
        // A paragraph's strut and its line pitch, as written.
        let para = |word: &str| {
            let line = tex.lines().find(|l| l.contains(word) && l.contains("\\fontsize")).unwrap();
            let pitch = num(line.split("\\fontsize").nth(1).unwrap().split_once('}').unwrap().1, "{");
            let tall = num(line.split("\\rule").nth(1).unwrap().split_once("{0pt}").unwrap().1, "{");
            (pitch, tall)
        };
        let (small, large) = (para("Small"), para("Large"));
        assert!(large.1 > small.1, "the larger text's line is taller: {small:?} {large:?}");
        // Lines meet at their struts: each paragraph's pitch is its strut's height.
        for (pitch, tall) in [small, large] {
            assert!((pitch - tall).abs() < 0.02, "pitch {pitch} and strut {tall} differ");
        }
        // The first paragraph's space before is not kept at the top of the box; the second's is.
        let from = tex.find("% TextBox").unwrap();
        let body = &tex[from..from + tex[from..].find("\\end{textblock*}").unwrap()];
        let (s_at, l_at) = (body.find("Small").unwrap(), body.find("Large").unwrap());
        assert!(!body[..s_at].contains("\\vspace") && body[s_at..l_at].contains("\\vspace"), "{body}");
        // Each paragraph's first baseline is set where the slide has it: TeX's record of the depth
        // above is adjusted first, the box starting with an empty line.
        let before = |at: usize| body[..at].lines().filter(|l| !l.starts_with("\\vspace")).nth_back(1).unwrap_or_default();
        assert!(before(s_at).starts_with("\\hbox{}\\prevdepth="), "{body}");
        assert!(before(l_at).starts_with("\\prevdepth=\\dimexpr\\prevdepth"), "{body}");
    }

    #[test]
    fn list_items_are_indented_as_on_the_slide_with_their_markers_hanging_in_front() {
        let mut s = Session::with_new();
        s.execute("insert.textBox", &json!({"rect": [40, 60, 600, 300]})).unwrap();
        s.execute("text.insert", &json!({"text": "Outer\nInner"})).unwrap();
        s.execute("text.select", &json!({"anchor": [0, 0], "caret": [1, 5]})).unwrap();
        s.execute("format.bullets", &json!({"char": "■"})).unwrap();
        s.execute("text.select", &json!({"anchor": [0, 0], "caret": [0, 5]})).unwrap();
        s.execute("format.paragraph", &json!({"indentLeft": 30, "indentFirst": -20})).unwrap();
        s.execute("text.select", &json!({"anchor": [1, 0], "caret": [1, 5]})).unwrap();
        s.execute("format.indent", &json!({})).unwrap();
        s.execute("format.paragraph", &json!({"indentLeft": 75, "indentFirst": -25})).unwrap();
        let tex = beamer(&s.doc().unwrap().doc, "deck").tex;
        let length = |key: &str| -> f64 {
            let at = tex.find(&format!("\\setlength{{{key}}}{{")).map(|i| i + key.len() + 13).expect(key);
            tex[at..].split("bp").next().unwrap().parse().unwrap()
        };
        // The inner list's margin is measured from the outer one's text.
        assert!((length("\\leftmargini") - 30.0).abs() < 0.01 && (length("\\leftmarginii") - 45.0).abs() < 0.01);
        // Each marker sits in a box as wide as its paragraph's hang, set from the box's left.
        let boxes: Vec<f64> = tex.split("\\makebox[").skip(1).map(|t| t.split("bp").next().unwrap().parse().unwrap()).collect();
        assert_eq!(boxes.len(), 2, "{tex}");
        assert!((boxes[0] - 20.0).abs() < 0.01 && (boxes[1] - 25.0).abs() < 0.01, "{boxes:?}");
    }

    #[test]
    fn a_marker_covers_the_ink_its_glyph_has_on_the_slide() {
        // A square's ink 2pt right of its origin, from 9pt to 3pt above the baseline (y down).
        let ink = deckcraft_geom::Rect::new(2.0, -9.0, 8.0, -3.0);
        let tex = marker_tex("■", 20.0, 20.0, None, Some(ink));
        let nums: Vec<f64> = tex
            .split("\\fill")
            .nth(1)
            .unwrap()
            .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .filter_map(|t| t.parse().ok())
            .collect();
        // TikZ's y points up: the square spans x 2…8 and y 3…9.
        assert_eq!(nums, vec![2.0, 3.0, 8.0, 9.0], "{tex}");
        assert!(tex.contains("\\path (0,0);"), "drawn from the glyph's origin: {tex}");
    }

    #[test]
    fn exported_lists_take_the_slides_spacing_and_lists_written_later_keep_beamers() {
        let mut s = Session::with_new();
        s.execute("slide.new", &json!({"layout": "titleAndContent", "title": "T", "body": "One\nTwo"})).unwrap();
        let tex = beamer(&s.doc().unwrap().doc, "deck").tex;
        let (head, body) = tex.split_once("\\begin{document}").unwrap();
        assert!(head.contains("\\newcommand\\dctightlists"));
        // Each list in the exported text is tightened inside its own text block, before it opens.
        let blocks: Vec<&str> = body.split("\\begin{textblock*}").skip(1).map(|b| b.split("\\end{textblock*}").next().unwrap()).collect();
        let listed: Vec<&&str> = blocks.iter().filter(|b| b.contains("\\begin{itemize}")).collect();
        assert!(!listed.is_empty());
        for b in &listed {
            let (tight, list) = (b.find("\\dctightlists").expect("tightened"), b.find("\\begin{itemize}").unwrap());
            assert!(tight < list, "{b}");
        }
        // Never outside a text block, where it would reach lists the author adds.
        let calls = body.matches("\\dctightlists").count();
        assert_eq!(calls, blocks.iter().map(|b| b.matches("\\dctightlists").count()).sum::<usize>());
    }

    #[test]
    fn master_graphics_backgrounds_and_typefaces_carry_over() {
        let mut s = Session::with_new();
        s.execute("slide.new", &json!({"layout": "titleOnly", "title": "Second"})).unwrap();
        s.execute("insert.textBox", &json!({"rect": [40, 200, 400, 80]})).unwrap();
        s.execute("text.insert", &json!({"text": "In Georgia"})).unwrap();
        s.execute("text.select", &json!({"anchor": [0, 0], "caret": [0, 10]})).unwrap();
        s.execute("format.font", &json!({"family": "Georgia"})).unwrap();
        s.execute("shape.insert", &json!({"preset": "rect", "rect": [0, 90, 960, 2]})).unwrap();
        let mut doc = deckcraft_model::Presentation::clone(&s.doc().unwrap().doc);
        // A rule on the master, a coloured master background.
        let mut rule = doc.slides[1].shapes.last().unwrap().clone();
        rule.name = "Rule".into();
        let master = std::sync::Arc::make_mut(&mut doc.masters[0]);
        master.shapes.push(rule);
        let fill = deckcraft_model::Fill::solid(deckcraft_model::ColorRef::rgb(deckcraft_model::Rgba { r: 20, g: 40, b: 90, a: 255 }));
        master.background = Some(deckcraft_model::Background::Fill { fill });
        for l in &mut master.layouts {
            l.background = None;
        }
        let tex = beamer(&doc, "deck").tex;
        let (preamble, body) = tex.split_once("\\begin{document}").unwrap();
        // The backdrop is defined once, before the document, and called by every frame.
        assert!(preamble.contains("\\newcommand{\\dcbackdropA}"));
        assert!(preamble.contains("% background") && preamble.contains("% Rule"));
        let frames = body.matches("\\begin{frame}").count();
        assert!(frames >= 2);
        assert_eq!(body.matches("\\dcbackdrop").count(), frames, "each frame draws what is behind it");
        // A slide that hides the master graphics keeps the background alone: another macro.
        std::sync::Arc::make_mut(&mut doc.slides[1]).show_master_shapes = false;
        let tex = beamer(&doc, "deck").tex;
        assert!(tex.contains("\\newcommand{\\dcbackdropB}"));
        // The run in another typeface switches to it, defined only if the font is installed.
        assert!(preamble.contains("\\IfFontExistsTF{Georgia}{\\newfontfamily\\dcfontA{Georgia}}"));
        assert!(body.contains("\\dcfontA In Georgia") || body.contains("\\dcfontA \\textcolor"));
    }

    #[test]
    fn a_table_keeps_its_style_fills_and_cell_text() {
        let mut s = Session::with_new();
        s.execute("insert.table", &json!({"rows": 3, "cols": 2, "rect": [60, 60, 400, 120]})).unwrap();
        s.execute("table.style", &json!({"style": "medium2-accent1"})).unwrap();
        for (r, c, t) in [(0, 0, "Head"), (1, 0, "Body"), (2, 1, "Last")] {
            s.execute("text.set", &json!({"cell": [r, c], "text": t})).unwrap();
        }
        s.execute("table.cellFill", &json!({"color": "#FFE08A", "cells": [[2, 0]]})).unwrap();
        let tex = beamer(&s.doc().unwrap().doc, "deck").tex;
        let start = tex.find("\\begin{tikzpicture}").unwrap();
        let picture = &tex[start..start + tex[start..].find("\\end{tikzpicture}").unwrap()];
        // Every cell painted, the header in another colour than the body; the cell's own shading.
        let fills: Vec<&str> = picture.lines().filter(|l| l.starts_with("\\path[fill=")).map(|l| l.split(']').next().unwrap()).collect();
        assert!(fills.len() >= 6, "a fill a cell: {fills:?}");
        assert_ne!(fills[0], fills[2], "header and body differ");
        assert!(picture.contains("red,255;green,224;blue,138"));
        // Each cell's text is a node in the picture.
        assert_eq!(picture.matches("\\node[").count(), 3);
        assert!(picture.find("Head").unwrap() < picture.find("Body").unwrap());
    }

    #[test]
    fn an_svg_picture_goes_to_powerpoint_with_a_png_and_comes_back_as_svg() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60"><circle cx="30" cy="30" r="25" fill="#06c"/></svg>"##;
        let mut s = crate::Session::with_new();
        let data = crate::cmd::base64_encode(svg);
        s.execute("insert.picture", &json!({"data": data, "name": "figure.svg"})).unwrap();
        let doc = &s.doc().unwrap().doc;
        let bytes = deckcraft_pptx::export_as_with(doc, "pptx", &crate::cmd::file::svg_png).unwrap();
        let back = deckcraft_pptx::import(&bytes).unwrap();
        let mut media = Vec::new();
        for sl in &back.slides {
            deckcraft_model::walk(&sl.shapes, &mut |sh, _| {
                if let deckcraft_model::ShapeKind::Picture { fill } = &sh.kind {
                    media.push(fill.media);
                }
            });
        }
        let item = back.media(media[0]).unwrap();
        assert_eq!(item.content_type, "image/svg+xml", "the picture is the SVG again");
        assert!(back.media.iter().any(|m| m.content_type == "image/png"), "written with a PNG for readers without SVG");
        // The LaTeX export includes it as a PDF of the drawing.
        let files = crate::cmd::file::tex_files(doc, "deck");
        assert!(files.iter().any(|(name, bytes)| name.ends_with(".pdf") && bytes.starts_with(b"%PDF")));
    }

    #[test]
    fn animations_become_the_steps_the_show_plays() {
        let mut s = Session::with_new();
        s.execute("insert.textBox", &json!({"rect": [60, 120, 500, 200]})).unwrap();
        s.execute("text.insert", &json!({"text": "One\nTwo"})).unwrap();
        s.execute("animation.add", &json!({"effect": "fade", "start": "onClick"})).unwrap();
        s.execute("animation.options", &json!({"textBuild": "byParagraph"})).unwrap();
        s.execute("shape.insert", &json!({"preset": "rect", "rect": [620, 140, 200, 120]})).unwrap();
        s.execute("animation.add", &json!({"effect": "fly", "start": "withPrevious"})).unwrap();
        s.execute("shape.insert", &json!({"preset": "ellipse", "rect": [620, 300, 200, 120]})).unwrap();
        s.execute("animation.add", &json!({"effect": "fadeOut", "class": "exit", "start": "onClick"})).unwrap();
        let tex = beamer(&s.doc().unwrap().doc, "deck").tex;
        // A paragraph a click; the shape that starts with the second paragraph shows with it.
        let step = |word: &str| tex.lines().position(|l| l.starts_with("\\onslide<") && l.contains(word)).map(|i| (i, tex.lines().nth(i)));
        let (one, line) = step("One").expect("first paragraph on click 1");
        assert!(line.is_some_and(|l| l.starts_with("\\onslide<2->{{\\fontsize{18}")), "{line:?}");
        let (two, line) = step("Two").expect("second paragraph on click 2");
        assert!(two > one && line.is_some_and(|l| l.starts_with("\\onslide<3->{{\\fontsize{18}")), "{line:?}");
        assert_eq!(tex.matches("\\onslide<3->{").count(), 2, "with the previous effect: the same step");
        // The exit leaves on the last click, a step that only it names.
        assert!(tex.contains("\\onslide<1-3>{") && tex.contains("\\only<4>{}"));
    }

    #[test]
    fn hidden_shapes_stay_out_and_turned_text_turns_with_its_shape() {
        let mut s = Session::with_new();
        s.execute("insert.textBox", &json!({"rect": [100, 100, 200, 40], "text": "Upright"})).unwrap();
        s.execute("insert.textBox", &json!({"rect": [400, 100, 200, 40], "text": "Sideways"})).unwrap();
        s.execute("shape.sizePosition", &json!({"rot": 270})).unwrap();
        s.execute("insert.textBox", &json!({"rect": [100, 300, 200, 40], "text": "Secret"})).unwrap();
        s.execute("shape.visible", &json!({"visible": false})).unwrap();
        let tex = beamer(&s.doc().unwrap().doc, "deck").tex;
        assert!(tex.contains("Upright") && !tex.contains("Secret"), "a hidden shape is not drawn");
        // Turned anticlockwise in TikZ by DrawingML's clockwise angle, about the box's centre.
        let at = tex.find("Sideways").unwrap();
        let before = &tex[..at];
        let node = before.rfind("\\node[rotate=").expect("the text in a turned node");
        assert!(before[node..].starts_with("\\node[rotate=-270,"), "{}", &before[node..]);
        let open = "\\begin{textblock*}{0bp}(";
        let block = before.rfind(open).expect("placed by its centre");
        assert!(block < node);
        // (The box keeps its 200pt width and fits its height to the text, from y = 100.)
        let (cx, cy) = before[block + open.len()..].split_once(')').unwrap().0.split_once(',').unwrap();
        let (cx, cy): (f64, f64) = (cx.trim_end_matches("bp").parse().unwrap(), cy.trim_end_matches("bp").parse().unwrap());
        assert!((cx - 500.0).abs() < 0.01 && cy > 100.0 && cy < 140.0, "centre ({cx}, {cy})");
    }

    #[test]
    fn text_breaks_between_words_ragged_as_on_the_slide_and_a_later_list_keeps_its_space() {
        let mut s = Session::with_new();
        s.execute("insert.textBox", &json!({"rect": [40, 60, 600, 300]})).unwrap();
        s.execute("text.insert", &json!({"text": "Intro\nOne"})).unwrap();
        s.execute("text.select", &json!({"anchor": [1, 0], "caret": [1, 3]})).unwrap();
        s.execute("format.bullets", &json!({"char": "•"})).unwrap();
        s.execute("format.paragraph", &json!({"spaceBefore": 12})).unwrap();
        let tex = beamer(&s.doc().unwrap().doc, "deck").tex;
        assert!(tex.contains("\\hyphenpenalty=10000"), "no hyphens");
        let intro = tex.lines().find(|l| l.contains("Intro")).unwrap();
        assert!(intro.contains("\\raggedright"), "left-aligned text is not justified: {intro}");
        // The list after the first paragraph starts after its first item's space before.
        let (i, list) = (tex.find("Intro").unwrap(), tex.find("\\begin{itemize}").unwrap());
        assert!(tex[i..list].contains("\\vspace{12bp}"), "{}", &tex[i..list]);
    }

    #[test]
    fn a_displayed_office_equation_is_centred_as_its_file_says() {
        let mut s = Session::with_new();
        s.execute("insert.textBox", &json!({"rect": [40, 60, 600, 100], "text": "x"})).unwrap();
        let mut doc = deckcraft_model::Presentation::clone(&s.doc().unwrap().doc);
        let omml =
            "<m:oMathPara><m:oMathParaPr><m:jc m:val=\"centerGroup\"/></m:oMathParaPr><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></m:oMathPara>";
        let para = std::sync::Arc::make_mut(&mut doc.slides[0])
            .shapes
            .last_mut()
            .and_then(|sh| sh.text.as_mut())
            .and_then(|t| t.paragraphs.first_mut())
            .unwrap();
        para.runs = vec![deckcraft_model::text::Run {
            kind: deckcraft_model::text::RunKind::Math { omml: omml.into() },
            ..deckcraft_model::text::Run::new("x")
        }];
        let tex = beamer(&doc, "deck").tex;
        let line = tex.lines().find(|l| l.contains("\\displaystyle")).expect("the equation");
        assert!(line.contains("\\centering"), "{line}");
    }

    #[test]
    fn a_latex_box_with_its_own_packages_and_a_diagram_exports_as_it_typesets() {
        let mut s = Session::with_new();
        let source = "\\usepackage{tikz-cd}\n\\begin{tikzcd} A \\arrow[r] & B \\end{tikzcd}";
        s.execute("latex.insertBox", &json!({"rect": [40, 40, 400, 200], "source": source, "size": 14})).unwrap();
        let tex = beamer(&s.doc().unwrap().doc, "deck").tex;
        let (preamble, body) = tex.split_once("\\begin{document}").unwrap();
        assert!(preamble.contains("\\usepackage{tikz-cd}") && !body.contains("\\usepackage{tikz-cd}"));
        // `&` in the frame: fragile. The box at its own size.
        let frame = body.split("\\begin{frame}").find(|f| f.contains("tikzcd")).unwrap();
        assert!(frame.starts_with("[plain,fragile]"), "{frame}");
        let at = frame.find("\\begin{tikzcd}").unwrap();
        assert!(frame[..at].trim_end().ends_with("{\\fontsize{14}{16.8}\\selectfont"), "{frame}");
    }

    #[test]
    fn latex_boxes_are_typeset_with_the_preamble_and_fonts_the_export_writes() {
        // A deck in Open Sans: its boxes get the export's own font lines, and the same mathematics.
        let mut s = Session::with_new();
        s.execute("file.new", &json!({"template": "Briefing"})).unwrap();
        let doc = &s.doc().unwrap().doc;
        let (boxes, tex) = (deckcraft_tex::box_preamble(doc), beamer(doc, "deck").tex);
        let (export, _) = tex.split_once("\\begin{document}").unwrap();
        assert!(export.contains(deckcraft_tex::preamble(doc).trim_end()), "the same base preamble");
        let fonts: Vec<&str> = boxes.lines().filter(|l| l.contains("Open Sans")).collect();
        assert!(!fonts.is_empty() && fonts.iter().all(|l| export.contains(l)), "{boxes}");
        // A deck in Latin Modern needs no font lines; a deck's own preamble is taken as it is.
        let plain = Session::with_new();
        let doc = &plain.doc().unwrap().doc;
        assert_eq!(deckcraft_tex::box_preamble(doc), deckcraft_tex::preamble(doc));
        let mut own = Session::with_new();
        own.execute("file.new", &json!({"template": "Briefing"})).unwrap();
        own.execute("latex.setPreamble", &json!({"preamble": "\\documentclass{beamer}\n\\usepackage{tikz}"})).unwrap();
        let doc = &own.doc().unwrap().doc;
        assert_eq!(deckcraft_tex::box_preamble(doc), "\\documentclass{beamer}\n\\usepackage{tikz}");
    }

    #[test]
    fn a_regular_face_name_tries_its_family_first() {
        let pre = deckcraft_tex::fonts::preamble("CMU Serif Roman", &[]);
        let (family, face) = (pre.find("\\IfFontExistsTF{CMU Serif}").expect("the family"), pre.find("\\IfFontExistsTF{CMU Serif Roman}").unwrap());
        assert!(family < face, "{pre}");
    }

    #[test]
    fn a_recoloured_picture_goes_as_the_slide_draws_it() {
        // A red picture made grey.
        let png = deckcraft_render::Image { width: 2, height: 2, pixels: [220, 30, 30, 255].repeat(4) }.to_png();
        let mut s = Session::with_new();
        s.execute("insert.picture", &json!({"data": crate::cmd::base64_encode(&png), "name": "p.png", "rect": [100, 100, 200, 100]})).unwrap();
        s.execute("picture.recolor", &json!({"preset": "grayscale"})).unwrap();
        let out = beamer(&s.doc().unwrap().doc, "deck");
        let name = out.tex.split("\\includegraphics[").nth(1).and_then(|t| t.split_once("]{")).map(|(_, t)| t.split('}').next().unwrap()).unwrap();
        let (_, bytes) = out.files.iter().find(|(n, _)| n == name).expect("the picture written");
        let img = deckcraft_render::decode_image(bytes).unwrap();
        let p = img.get_pixel(0, 0);
        assert!(p[0] == p[1] && p[1] == p[2], "grey as on the slide: {p:?}");
    }

    #[test]
    fn a_gradient_of_many_stops_keeps_them_all_and_their_transparency() {
        let mut s = Session::with_new();
        s.execute("shape.insert", &json!({"preset": "rect", "rect": [100, 100, 300, 200]})).unwrap();
        let stops = json!([[0.0, "#000000"], [0.3, "#FF0000"], [0.6, "#00FF00"], [1.0, "#0000FF"]]);
        s.execute("shape.fill", &json!({"gradient": {"stops": stops, "kind": "linear", "angle": 90}})).unwrap();
        let tex = beamer(&s.doc().unwrap().doc, "deck").tex;
        let decl = tex.lines().find(|l| l.starts_with("\\pgfdeclareverticalshading")).expect("a shading of its own");
        // Every stop, and the end colours carried to the shading's edges.
        assert_eq!(decl.matches("rgb(").count(), 4 + 2, "{decl}");
        assert!(tex.contains("shading=dcfade") && !tex.contains("\\pgfdeclarefading"), "opaque stops need no fading");
    }

    #[test]
    fn a_cropped_turned_picture_keeps_its_file_and_shows_the_kept_part() {
        let png = deckcraft_render::Image { width: 4, height: 2, pixels: vec![255; 4 * 2 * 4] }.to_png();
        let mut s = Session::with_new();
        s.execute("insert.picture", &json!({"data": crate::cmd::base64_encode(&png), "name": "p.png", "rect": [100, 100, 200, 100]})).unwrap();
        s.execute("picture.crop", &json!({"left": 0.25, "right": 0.25})).unwrap();
        s.execute("shape.sizePosition", &json!({"rot": 90})).unwrap();
        let tex = beamer(&s.doc().unwrap().doc, "deck").tex;
        // The whole picture, twice as wide as the box (half of it is cut off), shifted left by a
        // quarter of its width, behind a clip as large as the box; turned with its shape.
        let clip = tex.find("\\clip (0,0) rectangle (200,100);").expect("a clip as large as the box");
        let node = tex.find("at (-100,0) {\\includegraphics[width=400bp,height=100bp]").expect("the whole picture, shifted");
        assert!(clip < node);
        assert!(tex.contains("rotate around={-90:(100,50)}"));
        assert!(tex.contains("% cropped: left 25%, top 0%, right 25%, bottom 0%"));
    }
}
