//! Frames into slides. A frame of text alone fills its slide's content placeholder; a frame with
//! blocks, columns, pictures or LaTeX boxes gets shapes stacked down the content area, measured
//! once TeX has set their equations. Overlays become DeckTeX's overlays, sections its sections.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_geom::{Size, Xfrm};
use deckcraft_model::overlay::Overlay;
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::text::{Align as TAlign, Bullet, LevelStyle, Paragraph, Run, RunKind, RunProps, TextBody};
use deckcraft_model::{Geom, PhType, Presentation, Section, Shape, ShapeId, ShapeKind, Slide, SlideId};
use serde_json::json;

use super::parse::{Align, Elem, Frame, Inline, Item, Ov, Part, Preamble};
use crate::Result;
use crate::cmd::{NO_ID_SPACE, bad};

/// Reads a file the document names (relative to it): its resolved path and bytes.
pub(super) type Read<'a> = &'a dyn Fn(&str) -> Option<(String, Vec<u8>)>;

/// The space between stacked shapes, in points.
const GAP: f64 = 8.0;
/// The space between columns.
const COLUMN_GAP: f64 = 14.0;

/// A paragraph list's plain text (titles, notes, sections).
pub(super) fn plain_text(inl: &[Inline]) -> String {
    let mut s = String::new();
    for i in inl {
        match i {
            Inline::Text { text, .. } => s.push_str(text),
            Inline::Math(m) => {
                s.push('$');
                s.push_str(m);
                s.push('$');
            }
            Inline::Break => s.push(' '),
            Inline::Cite { keys, .. } => s.push_str(&format!("[{}]", keys.join(","))),
            Inline::Footnote(_) => {}
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where a frame's shapes go, measured after typesetting.
enum Node {
    /// A shape; `overlap` when it takes the place of the one before (alternatives under `\only`).
    Leaf { id: ShapeId, overlap: bool, figure: bool, align: Align },
    /// Columns side by side: each column's x, width and content.
    Row(Vec<(f64, f64, Vec<Node>)>),
    /// A block holding more than text: its title bar over its content, laid out in it (at `x`,
    /// `w` wide); the block grows to hold it.
    Framed { id: ShapeId, x: f64, w: f64, inner: Vec<Node> },
}

/// An `\includegraphics`: its file and size (a share of the line, beamer points, or a height).
struct FigureSpec<'s> {
    path: &'s str,
    width: Option<f64>,
    abs: Option<f64>,
    height: Option<f64>,
    align: Align,
}

struct Flow {
    slide: usize,
    x: f64,
    y: f64,
    w: f64,
    bottom: f64,
    nodes: Vec<Node>,
}

/// The master's body text styles, for text outside placeholders (sizes, list markers).
#[derive(Clone)]
struct BodyStyle {
    levels: Vec<LevelStyle>,
}

impl BodyStyle {
    fn level(&self, n: u8) -> LevelStyle {
        self.levels.get(usize::from(n)).or_else(|| self.levels.last()).cloned().unwrap_or_default()
    }
}

pub(super) struct Builder<'a> {
    pub doc: Presentation,
    pre: &'a Preamble,
    read: Read<'a>,
    pub warnings: Vec<String>,
    flows: Vec<Flow>,
    body: BodyStyle,
    /// The content area of a content slide: x, y, w, h.
    area: (f64, f64, f64, f64),
    /// Points of the slide per point of the beamer page.
    k: f64,
    cited: Vec<String>,
    /// The talk has a reference list: DeckTeX's is made once citations are known.
    bibliography: bool,
    pictures: HashMap<String, deckcraft_model::MediaId>,
    alert: [u8; 3],
    /// Content textpos places on the slide being made: x, y, width (slide points) and its nodes.
    placed: Vec<(f64, f64, f64, Vec<Node>)>,
}

/// The beamer page size the class options give (in points) and the matching slide size.
pub(super) fn page(options: &[String]) -> (Size, Size) {
    let ratio = options.iter().find_map(|o| o.strip_prefix("aspectratio=")).unwrap_or("43").trim().to_owned();
    let mm = |w: f64, h: f64| Size { width: w * 72.0 / 25.4, height: h * 72.0 / 25.4 };
    let paper = match ratio.as_str() {
        "169" => mm(160.0, 90.0),
        "1610" => mm(160.0, 100.0),
        "149" => mm(140.0, 90.0),
        "54" => mm(125.0, 100.0),
        "32" => mm(135.0, 90.0),
        "141" => mm(148.5, 105.0),
        _ => mm(128.0, 96.0),
    };
    let slide = Size { width: 960.0, height: (960.0 * paper.height / paper.width).round() };
    (paper, slide)
}

impl<'a> Builder<'a> {
    pub fn new(mut doc: Presentation, pre: &'a Preamble, read: Read<'a>, paper: Size) -> Self {
        let k = doc.slide_size.width / paper.width;
        doc.slides.clear();
        doc.sections.clear();
        let body = BodyStyle {
            levels: doc.masters.first().map(|m| (0..9).map(|n| m.body_style.level(n).cloned().unwrap_or_default()).collect()).unwrap_or_default(),
        };
        // The content area: the content layout's placeholder, else the master's body.
        let area = doc
            .masters
            .first()
            .and_then(|m| {
                let l = m.layouts.iter().find(|l| l.kind == deckcraft_model::LayoutType::TitleAndContent);
                l.and_then(|l| l.shapes.iter().find(|s| matches!(s.ph_type(), Some(PhType::Obj | PhType::Body))).and_then(|s| s.xfrm))
                    .or_else(|| m.shapes.iter().find(|s| matches!(s.ph_type(), Some(PhType::Body))).and_then(|s| s.xfrm))
            })
            .map_or((doc.slide_size.width * 0.06, doc.slide_size.height * 0.2, doc.slide_size.width * 0.88, doc.slide_size.height * 0.72), |x| {
                (x.x, x.y, x.w, x.h)
            });
        Builder {
            doc,
            pre,
            read,
            warnings: Vec::new(),
            flows: Vec::new(),
            body,
            area,
            k,
            cited: Vec::new(),
            bibliography: false,
            pictures: HashMap::new(),
            alert: [0xFF, 0x00, 0x00],
            placed: Vec::new(),
        }
    }

    fn warn(&mut self, w: String) {
        if !self.warnings.contains(&w) {
            self.warnings.push(w);
        }
    }

    fn id(&mut self) -> Result<ShapeId> {
        self.doc.alloc_id().map(ShapeId).ok_or_else(|| bad("file.open", NO_ID_SPACE))
    }

    fn new_slide(&mut self, layout: &str) -> Result<Slide> {
        let key = json!(layout);
        let l = crate::cmd::slide::find_layout(&self.doc, &key, 0)
            .or_else(|| crate::cmd::slide::find_layout(&self.doc, &json!("titleOnly"), 0))
            .ok_or_else(|| bad("file.open", format!("the theme has no `{layout}` layout")))?;
        deckcraft_model::defaults::new_slide(&mut self.doc, l).ok_or_else(|| bad("file.open", NO_ID_SPACE))
    }

    /// All the parts, in order.
    pub fn parts(&mut self, parts: &[Part]) -> Result<()> {
        // The section names an outline lists.
        let names: Vec<String> = parts
            .iter()
            .filter_map(|p| match p {
                Part::Section(n) if !n.trim().is_empty() => Some(n.trim().to_owned()),
                _ => None,
            })
            .collect();
        let mut current: Option<usize> = None;
        let mut sections: Vec<Section> = Vec::new();
        let mut leading: Vec<SlideId> = Vec::new();
        for part in parts {
            match part {
                Part::Section(name) => {
                    current = Some(current.map_or(0, |c| c + 1));
                    sections.push(Section { name: name.trim().to_owned(), slides: Vec::new() });
                }
                Part::Note(text) => {
                    if let Some(last) = self.doc.slides.last_mut() {
                        let sl = Arc::make_mut(last);
                        let old = sl.notes.text();
                        let joined = if old.trim().is_empty() { text.clone() } else { format!("{old}\n{text}") };
                        sl.notes = TextBody::from_text(&joined);
                    }
                }
                Part::Frame(frame) => {
                    let n = self.doc.slides.len();
                    self.frame(frame, &names, current)?;
                    for sl in &self.doc.slides[n..] {
                        match sections.last_mut() {
                            Some(sec) => sec.slides.push(sl.id),
                            None => leading.push(sl.id),
                        }
                    }
                }
            }
        }
        if !sections.is_empty() {
            if !leading.is_empty() {
                sections.insert(0, Section { name: "Default Section".into(), slides: leading });
            }
            self.doc.sections = sections;
        }
        Ok(())
    }

    fn frame(&mut self, f: &Frame, names: &[String], current: Option<usize>) -> Result<()> {
        let real: Vec<&Elem> = f.elems.iter().filter(|e| !matches!(e, Elem::Pause)).collect();
        if real.iter().any(|e| matches!(e, Elem::Title)) {
            return self.title_slide(f);
        }
        if real.iter().any(|e| matches!(e, Elem::Bibliography)) {
            self.bibliography = true;
            return Ok(());
        }
        if let Some(Elem::Toc { current: here }) = real.iter().find(|e| matches!(e, Elem::Toc { .. })) {
            let mut slide = crate::cmd::outline::outline_slide(&mut self.doc, names, if *here { current } else { None })?;
            if !f.title.is_empty() {
                set_title(&mut slide, self.paragraph(&f.title, None, 0, None));
            }
            self.doc.slides.push(Arc::new(slide));
            return Ok(());
        }
        let has_title = !f.title.is_empty();
        let text_only = real.iter().all(|e| matches!(e, Elem::Para { .. } | Elem::List { .. } | Elem::Math { .. }));
        let mut slide = self.new_slide(if !has_title {
            "blank"
        } else if text_only {
            "titleAndContent"
        } else {
            "titleOnly"
        })?;
        if has_title {
            let align = (f.title_align != Align::Left).then_some(f.title_align);
            let mut title = self.paragraph(&f.title, align, 0, None);
            if !f.subtitle.is_empty() {
                title.runs.push(Run { text: "\u{b}".into(), props: RunProps::default(), kind: RunKind::Break });
                let sub = self.paragraph(&f.subtitle, None, 0, None);
                for mut r in sub.runs {
                    r.props.size = Some(r.props.size.unwrap_or(18.0).min(18.0));
                    title.runs.push(r);
                }
            }
            set_title(&mut slide, title);
        }
        if !f.notes.trim().is_empty() {
            slide.notes = TextBody::from_text(&f.notes);
        }
        if has_title && text_only {
            let paras = self.paragraphs(&f.elems, false);
            let step = f.elems.iter().any(|e| matches!(e, Elem::List { step: true, .. }));
            if let Some(sh) = slide.shapes.iter_mut().find(|s| matches!(s.ph_type(), Some(PhType::Obj | PhType::Body))) {
                let mut body = TextBody { paragraphs: paras, ..Default::default() };
                body.body.autofit = Some(deckcraft_model::text::AutoFit::Shrink { font_scale: Some(1.0), line_reduction: 0.0 });
                sh.text = Some(body);
                if step {
                    sh.overlay = Some(Overlay { items: "+-".into(), ..Default::default() });
                }
            }
            self.doc.slides.push(Arc::new(slide));
            return Ok(());
        }
        // Free placement: the content placeholder goes; shapes are stacked in its area.
        slide.shapes.retain(|s| !matches!(s.ph_type(), Some(PhType::Obj | PhType::Body)));
        let (x, y, w, h) = self.area;
        let mut shapes = Vec::new();
        let mut pause = false;
        let nodes = self.place(&f.elems, x, w, &mut shapes, &mut pause)?;
        slide.shapes.extend(shapes);
        let index = self.doc.slides.len();
        self.flows.push(Flow { slide: index, x, y, w, bottom: y + h, nodes });
        let bottom = self.doc.slide_size.height;
        for (px, py, pw, nodes) in std::mem::take(&mut self.placed) {
            self.flows.push(Flow { slide: index, x: px, y: py, w: pw, bottom, nodes });
        }
        self.doc.slides.push(Arc::new(slide));
        Ok(())
    }

    fn title_slide(&mut self, _f: &Frame) -> Result<()> {
        let mut slide = self.new_slide("title")?;
        let pre = self.pre;
        let no_bib = HashMap::new();
        let parse = |src: &str| -> Vec<Vec<Inline>> {
            // One paragraph a line (`\\`), white space and `\hspace` gone.
            let mut p = super::parse::Parser::new(pre, &no_bib);
            let inl = p.inline(src);
            let mut lines = vec![Vec::new()];
            for i in inl {
                if matches!(i, Inline::Break) {
                    lines.push(Vec::new());
                } else if let Some(l) = lines.last_mut() {
                    l.push(i);
                }
            }
            // Each line without the spaces `\hspace` left at its ends.
            for l in &mut lines {
                if let Some(Inline::Text { text, .. }) = l.first_mut() {
                    *text = text.trim_start().to_owned();
                }
                if let Some(Inline::Text { text, .. }) = l.last_mut() {
                    *text = text.trim_end().to_owned();
                }
            }
            lines.into_iter().filter(|l| !plain_text(l).trim().is_empty()).collect()
        };
        let title: Vec<Inline> = parse(&pre.title)
            .into_iter()
            .enumerate()
            .flat_map(|(n, mut l)| {
                if n > 0 {
                    l.insert(0, Inline::Break);
                }
                l
            })
            .collect();
        let mut lines: Vec<Vec<Inline>> = Vec::new();
        for src in [&pre.subtitle, &pre.author, &pre.institute, &pre.date] {
            lines.extend(parse(src));
        }
        // A `\collaborators`-like macro some classes print on the title page.
        let title_para = self.paragraph(&title, None, 0, None);
        let sub: Vec<Paragraph> = lines.iter().map(|l| self.paragraph(l, None, 0, None)).collect();
        for sh in &mut slide.shapes {
            match sh.ph_type() {
                Some(k) if k.is_title() => sh.text = Some(TextBody { paragraphs: vec![title_para.clone()], ..Default::default() }),
                Some(PhType::SubTitle | PhType::Body) if !sub.is_empty() => {
                    sh.text = Some(TextBody { paragraphs: sub.clone(), ..Default::default() })
                }
                _ => {}
            }
        }
        self.doc.slides.push(Arc::new(slide));
        Ok(())
    }

    /// Shapes for `elems` in a column `x`, `w` wide; their nodes for the stacking pass.
    fn place(&mut self, elems: &[Elem], x: f64, w: f64, shapes: &mut Vec<Shape>, pause: &mut bool) -> Result<Vec<Node>> {
        let mut nodes = Vec::new();
        let mut text: Vec<Elem> = Vec::new();
        let mut prev_only = false;
        let flush = |b: &mut Self, text: &mut Vec<Elem>, shapes: &mut Vec<Shape>, nodes: &mut Vec<Node>, pause: &mut bool| -> Result<()> {
            if text.is_empty() {
                return Ok(());
            }
            let mut paras = b.paragraphs(text, true);
            if std::mem::take(pause)
                && let Some(p) = paras.first_mut()
            {
                p.overlay.get_or_insert_with(Overlay::default).pause = true;
            }
            let step = text.iter().any(|e| matches!(e, Elem::List { step: true, .. }));
            text.clear();
            let id = b.id()?;
            let mut body = TextBody { paragraphs: paras, ..Default::default() };
            body.body.wrap = Some(true);
            let shape = Shape {
                id,
                name: format!("Text {}", id.0),
                xfrm: Some(Xfrm::new(x, 0.0, w, 40.0)),
                geom: Geom::preset("rect"),
                text_box: true,
                text: Some(body),
                overlay: step.then(|| Overlay { items: "+-".into(), ..Default::default() }),
                ..Default::default()
            };
            shapes.push(shape);
            nodes.push(Node::Leaf { id, overlap: false, figure: false, align: Align::Left });
            Ok(())
        };
        for e in elems {
            match e {
                Elem::Pause => {
                    if text.is_empty() {
                        *pause = true;
                    } else {
                        text.push(Elem::Pause);
                    }
                }
                Elem::Para { .. } | Elem::List { .. } | Elem::Math { .. } => {
                    text.push(e.clone());
                    prev_only = false;
                }
                Elem::Block { kind, title, body, ov }
                    if body.iter().any(|e| matches!(e, Elem::Columns(_) | Elem::Figure { .. } | Elem::Raw { .. } | Elem::Block { .. }))
                        || stepped(body) =>
                {
                    // Pictures, columns or LaTeX in the block, or text shown step by step (a
                    // table cell has no steps): shapes laid out inside it.
                    flush(self, &mut text, shapes, &mut nodes, pause)?;
                    let size = self.body.level(0).run.size.unwrap_or(18.0) - 1.0;
                    let mut tp = self.paragraph(title, None, 0, Some(size));
                    for r in &mut tp.runs {
                        r.props.bold = Some(true);
                    }
                    let mut shape = crate::cmd::block::block_shape(kind, vec![tp], Vec::new(), Xfrm::new(x, 0.0, w, 120.0), 28.0);
                    shape.id = self.id()?;
                    shape.name = format!("Block {}", shape.id.0);
                    let id = shape.id;
                    let overlap = prev_only && ov.only;
                    let p = std::mem::take(pause);
                    apply_ov(&mut shape, ov, p);
                    shapes.push(shape);
                    let first = shapes.len();
                    let mut inner_pause = false;
                    let inner = self.place(body, x + 6.0, w - 12.0, shapes, &mut inner_pause)?;
                    // What is in the block shows with it.
                    for sh in &mut shapes[first..] {
                        if sh.overlay.as_ref().is_none_or(|o| o.spec.is_empty()) && (!ov.spec.is_empty() || p || ov.pause) {
                            let o = sh.overlay.get_or_insert_with(Overlay::default);
                            o.spec = ov.spec.clone();
                            o.pause |= p || ov.pause;
                            o.only = ov.only;
                        }
                    }
                    let _ = overlap;
                    nodes.push(Node::Framed { id, x: x + 6.0, w: w - 12.0, inner });
                    prev_only = ov.only;
                }
                Elem::Block { kind, title, body, ov } => {
                    flush(self, &mut text, shapes, &mut nodes, pause)?;
                    let size = self.body.level(0).run.size.unwrap_or(18.0) - 1.0;
                    let mut tp = self.paragraph(title, None, 0, Some(size));
                    for r in &mut tp.runs {
                        r.props.bold = Some(true);
                    }
                    let bp = self.paragraphs(body, true);
                    let bp = bp
                        .into_iter()
                        .map(|mut p| {
                            for r in &mut p.runs {
                                r.props.size = Some(r.props.size.unwrap_or(size).min(size));
                            }
                            p.end_props.size = Some(size);
                            p
                        })
                        .collect();
                    let mut shape = crate::cmd::block::block_shape(kind, vec![tp], bp, Xfrm::new(x, 0.0, w, 120.0), 28.0);
                    shape.id = self.id()?;
                    shape.name = format!("Block {}", shape.id.0);
                    let overlap = prev_only && ov.only;
                    apply_ov(&mut shape, ov, std::mem::take(pause));
                    nodes.push(Node::Leaf { id: shape.id, overlap, figure: false, align: Align::Left });
                    prev_only = ov.only;
                    shapes.push(shape);
                }
                Elem::Columns(cols) => {
                    flush(self, &mut text, shapes, &mut nodes, pause)?;
                    let n = cols.len().max(1) as f64;
                    let total: f64 = cols.iter().map(|(s, _)| *s).sum::<f64>().max(1.0);
                    let avail = w - COLUMN_GAP * (n - 1.0);
                    let mut cx = x;
                    let mut row = Vec::new();
                    for (share, content) in cols {
                        let cw = (avail * share / total).max(40.0);
                        let mut p = std::mem::take(pause);
                        let inner = self.place(content, cx, cw, shapes, &mut p)?;
                        row.push((cx, cw, inner));
                        cx += cw + COLUMN_GAP;
                    }
                    nodes.push(Node::Row(row));
                    prev_only = false;
                }
                Elem::Figure { path, width, abs, height, align, ov } => {
                    flush(self, &mut text, shapes, &mut nodes, pause)?;
                    let spec = FigureSpec { path, width: *width, abs: *abs, height: *height, align: *align };
                    let Some(mut shape) = self.figure(&spec, x, w)? else { continue };
                    let overlap = prev_only && ov.only;
                    apply_ov(&mut shape, ov, std::mem::take(pause));
                    nodes.push(Node::Leaf { id: shape.id, overlap, figure: true, align: *align });
                    prev_only = ov.only;
                    shapes.push(shape);
                }
                Elem::Raw { source, ov } => {
                    flush(self, &mut text, shapes, &mut nodes, pause)?;
                    let size = self.body.level(0).run.size.unwrap_or(18.0);
                    let mut shape = crate::cmd::latex::latex_box(Xfrm::new(x, 0.0, w, 60.0), source, size);
                    shape.id = self.id()?;
                    shape.name = format!("LaTeX {}", shape.id.0);
                    let overlap = prev_only && ov.only;
                    apply_ov(&mut shape, ov, std::mem::take(pause));
                    nodes.push(Node::Leaf { id: shape.id, overlap, figure: false, align: Align::Left });
                    prev_only = ov.only;
                    shapes.push(shape);
                }
                Elem::Placed { x: bx, y: by, w: bw, body } => {
                    // Where textpos puts it, scaled from the beamer page to the slide.
                    flush(self, &mut text, shapes, &mut nodes, pause)?;
                    let (px, py) = (bx * self.k, by * self.k);
                    let pw = (bw * self.k).min(self.doc.slide_size.width - px).max(20.0);
                    let mut p = std::mem::take(pause);
                    let inner = self.place(body, px, pw, shapes, &mut p)?;
                    self.placed.push((px, py, pw, inner));
                }
                Elem::Toc { .. } | Elem::Title | Elem::Bibliography => {}
            }
        }
        flush(self, &mut text, shapes, &mut nodes, pause)?;
        Ok(nodes)
    }

    /// A picture shape for `spec`'s file (tried as written, then with the usual extensions) in the
    /// column at `x`, `col_w` wide.
    fn figure(&mut self, spec: &FigureSpec, x: f64, col_w: f64) -> Result<Option<Shape>> {
        let FigureSpec { path, width, abs, height, align } = *spec;
        let found = ["", ".pdf", ".png", ".jpg", ".jpeg", ".svg", ".emf"].iter().find_map(|ext| (self.read)(&format!("{path}{ext}")));
        let Some((full, bytes)) = found else {
            self.warn(format!("picture `{path}` not found beside the document"));
            return Ok(None);
        };
        let name = std::path::Path::new(&full).file_name().map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned());
        let ct = crate::cmd::insert::content_type(&name, &bytes);
        if !ct.starts_with("image/") && ct != "application/pdf" {
            self.warn(format!("picture `{path}` is in a format DeckTeX cannot show"));
            return Ok(None);
        }
        let (nw, nh) = deckcraft_render::picture_natural_size(&bytes).map(|(w, h)| (w * 0.75, h * 0.75)).unwrap_or((288.0, 216.0));
        let aspect = nh / nw.max(1e-6);
        let mut w = match (width, abs, height) {
            (Some(s), _, _) if s > 0.0 => s * col_w,
            (Some(s), _, _) => -s * nw * self.k,
            (None, Some(a), _) => a * self.k,
            (None, None, Some(h)) => h * self.k / aspect.max(1e-6),
            _ => nw * self.k,
        };
        w = w.min(col_w).max(8.0);
        let h = w * aspect;
        let media = match self.pictures.get(&full) {
            Some(m) => *m,
            None => {
                let m = self.doc.add_media(&name, ct, bytes).ok_or_else(|| bad("file.open", NO_ID_SPACE))?;
                self.pictures.insert(full, m);
                m
            }
        };
        let px = match align {
            Align::Center => x + (col_w - w) / 2.0,
            Align::Right => x + col_w - w,
            Align::Left => x,
        };
        Ok(Some(Shape {
            id: self.id()?,
            name: name.clone(),
            descr: name,
            xfrm: Some(Xfrm::new(px, 0.0, w, h)),
            kind: ShapeKind::Picture { fill: deckcraft_model::style::PictureFill { media, ..Default::default() } },
            ..Default::default()
        }))
    }

    /// Paragraphs of text-level elements; `explicit` gives list markers, sizes and indents
    /// outright (text outside a body placeholder does not inherit the master's).
    fn paragraphs(&mut self, elems: &[Elem], explicit: bool) -> Vec<Paragraph> {
        let mut out = Vec::new();
        let mut pause = false;
        self.paras_into(elems, 0, explicit, &mut pause, &mut out);
        out
    }

    fn paras_into(&mut self, elems: &[Elem], level: u8, explicit: bool, pause: &mut bool, out: &mut Vec<Paragraph>) {
        for e in elems {
            match e {
                Elem::Pause => *pause = true,
                Elem::Para { inl, align, ov } => {
                    let mut p = self.paragraph(inl, Some(*align), level, None);
                    p.props.bullet = Some(Bullet::None);
                    if level == 0 || explicit {
                        p.props.margin_left = Some(self.indent(level, explicit));
                        p.props.indent = Some(0.0);
                    }
                    self.size_for(&mut p, level, explicit);
                    para_ov(&mut p, ov, std::mem::take(pause), "");
                    out.push(p);
                }
                Elem::Math { latex, numbered, ov } => {
                    let props = RunProps { size: self.size_of(level, explicit), ..Default::default() };
                    let mut p = Paragraph {
                        runs: vec![Run {
                            text: latex.clone(),
                            props: props.clone(),
                            kind: RunKind::Equation { latex: latex.clone(), display: true, numbered: *numbered },
                        }],
                        end_props: props,
                        level,
                        ..Default::default()
                    };
                    p.props.bullet = Some(Bullet::None);
                    p.props.margin_left = Some(self.indent(level, true));
                    p.props.indent = Some(0.0);
                    // Displayed, as beamer sets it: centred.
                    p.props.align = Some(TAlign::Center);
                    para_ov(&mut p, ov, std::mem::take(pause), "");
                    out.push(p);
                }
                Elem::List { numbered, items, ov, .. } => {
                    for (n, Item { spec, body }) in items.iter().enumerate() {
                        let mut first = true;
                        for part in body {
                            match part {
                                Elem::Para { inl, align, ov: pov } if first => {
                                    first = false;
                                    let mut p = self.paragraph(inl, Some(*align), level, None);
                                    if *numbered {
                                        p.props.bullet = Some(Bullet::AutoNum { scheme: "arabicPeriod".into(), start_at: 1 });
                                    }
                                    if explicit {
                                        let st = self.body.level(level);
                                        if !*numbered {
                                            p.props.bullet = st.para.bullet.clone().or(Some(Bullet::Char { char: "•".into() }));
                                            p.props.bullet_color = st.para.bullet_color.clone();
                                            p.props.bullet_size = st.para.bullet_size;
                                        }
                                        p.props.margin_left = Some(st.para.margin_left.unwrap_or(18.0 + 20.0 * f64::from(level)));
                                        p.props.indent = Some(st.para.indent.unwrap_or(-18.0));
                                        p.props.space_before = st.para.space_before;
                                    }
                                    self.size_for(&mut p, level, explicit);
                                    let s = if spec.is_empty() { pov.spec.clone() } else { spec.clone() };
                                    let overlay = Ov { spec: s, ..ov.clone() };
                                    para_ov(&mut p, &overlay, std::mem::take(pause) || (n == 0 && ov.pause), "");
                                    out.push(p);
                                }
                                Elem::List { .. } => self.paras_into(std::slice::from_ref(part), level + 1, explicit, pause, out),
                                other => {
                                    // Text after the item's first paragraph: under it, no marker.
                                    let start = out.len();
                                    self.paras_into(std::slice::from_ref(other), level, explicit, pause, out);
                                    for p in &mut out[start..] {
                                        p.props.bullet = Some(Bullet::None);
                                        p.props.margin_left = Some(self.indent(level, true) + 18.0);
                                        if !spec.is_empty() {
                                            p.overlay.get_or_insert_with(Overlay::default).spec = spec.clone();
                                        }
                                    }
                                    first = false;
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn indent(&self, level: u8, explicit: bool) -> f64 {
        if explicit { self.body.level(level).para.margin_left.unwrap_or(0.0).max(0.0) * f64::from(level.min(1)) } else { 0.0 }
    }

    fn size_of(&self, level: u8, explicit: bool) -> Option<f64> {
        if explicit { self.body.level(level).run.size.or(Some(18.0)) } else { None }
    }

    fn size_for(&self, p: &mut Paragraph, level: u8, explicit: bool) {
        if let Some(size) = self.size_of(level, explicit) {
            for r in &mut p.runs {
                r.props.size.get_or_insert(size);
            }
            p.end_props.size = Some(size);
        }
    }

    /// One paragraph of inline content.
    fn paragraph(&mut self, inl: &[Inline], align: Option<Align>, level: u8, size: Option<f64>) -> Paragraph {
        let mut runs = Vec::new();
        for i in inl {
            let base = RunProps { size, ..Default::default() };
            match i {
                Inline::Text { text, bold, italic, color, alert } => {
                    let mut props = base;
                    if *bold {
                        props.bold = Some(true);
                    }
                    if *italic {
                        props.italic = Some(true);
                    }
                    let c = if *alert { Some(self.alert) } else { *color };
                    if let Some([r, g, b]) = c {
                        props.fill = Some(Fill::solid(ColorRef::rgb(deckcraft_color::Rgba { r, g, b, a: 255 })));
                    }
                    runs.push(Run { text: text.clone(), props, kind: RunKind::Text });
                }
                Inline::Math(latex) => runs.push(Run {
                    text: latex.clone(),
                    props: base,
                    kind: RunKind::Equation { latex: latex.clone(), display: false, numbered: false },
                }),
                Inline::Cite { keys, textual } => {
                    for k in keys {
                        if !self.cited.contains(k) {
                            self.cited.push(k.clone());
                        }
                    }
                    runs.push(Run { text: keys.join(","), props: base, kind: RunKind::Cite { keys: keys.clone(), textual: *textual } });
                }
                Inline::Footnote(text) => runs.push(Run { text: String::new(), props: base, kind: RunKind::Footnote { text: text.clone() } }),
                Inline::Break => runs.push(Run { text: "\u{b}".into(), props: base, kind: RunKind::Break }),
            }
        }
        let mut p = Paragraph { runs, level, ..Default::default() };
        p.end_props.size = size;
        p.props.align = match align {
            Some(Align::Center) => Some(TAlign::Center),
            Some(Align::Right) => Some(TAlign::Right),
            _ => None,
        };
        p
    }

    /// The deck's LaTeX: the preamble its equations need, its bibliography and the cited entries.
    pub fn latex(&mut self, bib_files: Vec<String>, entries: Vec<deckcraft_model::bib::BibEntry>) {
        let preamble = format!("{}{}", deckcraft_tex::SANS_PREAMBLE, self.pre.tex);
        let references = entries.into_iter().filter(|e| self.cited.contains(&e.key)).collect();
        self.doc.latex = Some(deckcraft_model::LatexDeck { preamble, bib_files, references, ..Default::default() });
        // The reference list at the end, in the last section.
        if self.bibliography && !self.cited.is_empty() {
            let before: Vec<SlideId> = self.doc.slides.iter().map(|s| s.id).collect();
            match crate::cmd::cite::reference_slides(&mut self.doc, &mut crate::Selection::default()) {
                Ok(_) => {
                    let added: Vec<SlideId> = self.doc.slides.iter().map(|s| s.id).filter(|id| !before.contains(id)).collect();
                    if let Some(sec) = self.doc.sections.last_mut() {
                        sec.slides.extend(added);
                    }
                }
                Err(e) => self.warn(format!("the reference list was not made: {e}")),
            }
        }
    }

    /// Measures the stacked shapes (after TeX has set what it needs to) and puts them in place.
    pub fn stack(&mut self) {
        let flows = std::mem::take(&mut self.flows);
        // A first measure asks TeX for every equation and box; then wait for it.
        for f in &flows {
            let mut tmp = Vec::new();
            self.measure_nodes(f.slide, &f.nodes, &mut tmp);
        }
        deckcraft_tex::request(&self.doc);
        #[cfg(not(target_arch = "wasm32"))]
        if !deckcraft_tex::wait_idle(std::time::Duration::from_secs(90)) {
            self.warn("TeX took too long: some equations were measured before they were set".into());
        }
        for f in flows {
            let mut place: Vec<(ShapeId, f64, f64, f64)> = Vec::new();
            let end = self.lay(f.slide, &f.nodes, f.y, &mut place);
            // Past the slide's edge is too far; past the content area, pictures give up room.
            let edge = self.doc.slide_size.height - 4.0;
            let mut scale = 1.0;
            if end > f.bottom {
                // Too tall: pictures give up room first (down to 40 %).
                let fig_h: f64 = self.figure_height(f.slide, &f.nodes);
                let over = end - f.bottom;
                if fig_h > 0.0 {
                    scale = ((fig_h - over) / fig_h).clamp(0.4, 1.0);
                    self.scale_figures(f.slide, &f.nodes, scale, f.x, f.w);
                    place.clear();
                    let end2 = self.lay(f.slide, &f.nodes, f.y, &mut place);
                    if end2 > edge {
                        self.warn(format!("slide {}: its content runs below the slide", f.slide + 1));
                    }
                } else if end > edge {
                    self.warn(format!("slide {}: its content runs below the slide", f.slide + 1));
                }
            }
            let _ = scale;
            if let Some(slide) = self.doc.slides.get_mut(f.slide) {
                let slide = Arc::make_mut(slide);
                for (id, y, h, _) in place {
                    if let Some(sh) = deckcraft_model::find_shape_mut(&mut slide.shapes, id)
                        && let Some(x) = sh.xfrm.as_mut()
                    {
                        x.y = y;
                        x.h = h;
                        if let ShapeKind::Table(t) = &mut sh.kind {
                            let title = t.rows.first().map_or(0.0, |r| r.height);
                            if let Some(body) = t.rows.get_mut(1) {
                                body.height = (h - title).max(10.0);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Lays `nodes` out from `y`; returns where they end.
    fn lay(&mut self, slide: usize, nodes: &[Node], y: f64, place: &mut Vec<(ShapeId, f64, f64, f64)>) -> f64 {
        let mut y = y;
        let mut prev: Option<(f64, f64)> = None;
        for (n, node) in nodes.iter().enumerate() {
            match node {
                Node::Leaf { id, overlap, .. } => {
                    let h = self.height(slide, *id).unwrap_or(40.0);
                    let top = match (overlap, prev) {
                        (true, Some((t, _))) => t,
                        _ => {
                            if n > 0 {
                                y += GAP;
                            }
                            y
                        }
                    };
                    place.push((*id, top, h, 0.0));
                    let end = top + h;
                    y = y.max(end);
                    prev = Some((top, end));
                }
                Node::Row(cols) => {
                    if n > 0 {
                        y += GAP;
                    }
                    let mut end = y;
                    for (_, _, inner) in cols {
                        end = end.max(self.lay(slide, inner, y, place));
                    }
                    y = end;
                    prev = None;
                }
                Node::Framed { id, inner, .. } => {
                    if n > 0 {
                        y += GAP;
                    }
                    let top = y;
                    let title = self.title_height(slide, *id);
                    let end = self.lay(slide, inner, top + title + 6.0, place);
                    let h = end + 6.0 - top;
                    place.push((*id, top, h, 0.0));
                    y = top + h;
                    prev = Some((top, y));
                }
            }
        }
        y
    }

    /// The height of a block's title bar.
    fn title_height(&self, slide: usize, id: ShapeId) -> f64 {
        self.doc
            .slides
            .get(slide)
            .and_then(|s| deckcraft_model::find_shape(&s.shapes, id))
            .and_then(|s| match &s.kind {
                ShapeKind::Table(t) => t.rows.first().map(|r| r.height),
                _ => None,
            })
            .unwrap_or(28.0)
    }

    fn measure_nodes(&mut self, slide: usize, nodes: &[Node], out: &mut Vec<f64>) {
        for node in nodes {
            match node {
                Node::Leaf { id, .. } => out.push(self.height(slide, *id).unwrap_or(0.0)),
                Node::Row(cols) => {
                    for (_, _, inner) in cols {
                        self.measure_nodes(slide, inner, out);
                    }
                }
                Node::Framed { inner, .. } => self.measure_nodes(slide, inner, out),
            }
        }
    }

    fn figure_height(&self, slide: usize, nodes: &[Node]) -> f64 {
        let mut h = 0.0;
        for node in nodes {
            match node {
                Node::Leaf { id, figure: true, .. } => {
                    h += self
                        .doc
                        .slides
                        .get(slide)
                        .and_then(|s| deckcraft_model::find_shape(&s.shapes, *id))
                        .and_then(|s| s.xfrm)
                        .map_or(0.0, |x| x.h);
                }
                Node::Row(cols) => {
                    h += cols.iter().map(|(_, _, inner)| self.figure_height(slide, inner)).fold(0.0, f64::max);
                }
                Node::Framed { inner, .. } => h += self.figure_height(slide, inner),
                Node::Leaf { .. } => {}
            }
        }
        h
    }

    fn scale_figures(&mut self, slide: usize, nodes: &[Node], k: f64, x: f64, w: f64) {
        for node in nodes {
            match node {
                Node::Leaf { id, figure: true, align, .. } => {
                    if let Some(s) = self.doc.slides.get_mut(slide) {
                        let s = Arc::make_mut(s);
                        if let Some(sh) = deckcraft_model::find_shape_mut(&mut s.shapes, *id)
                            && let Some(xf) = sh.xfrm.as_mut()
                        {
                            let (nw, nh) = (xf.w * k, xf.h * k);
                            xf.x = match align {
                                Align::Center => x + (w - nw) / 2.0,
                                Align::Right => x + w - nw,
                                Align::Left => xf.x,
                            };
                            xf.w = nw;
                            xf.h = nh;
                        }
                    }
                }
                Node::Row(cols) => {
                    for (cx, cw, inner) in cols {
                        self.scale_figures(slide, inner, k, *cx, *cw);
                    }
                }
                Node::Framed { x, w, inner, .. } => self.scale_figures(slide, inner, k, *x, *w),
                Node::Leaf { .. } => {}
            }
        }
    }

    /// The height shape `id` needs: its text's, its block's rows', TeX's box, or its own.
    fn height(&self, slide: usize, id: ShapeId) -> Option<f64> {
        let sl = self.doc.slides.get(slide)?;
        let sh = deckcraft_model::find_shape(&sl.shapes, id)?;
        let x = sh.xfrm?;
        let ctx = deckcraft_model::resolve::Ctx::for_slide(&self.doc, sl)?;
        if sh.text.as_ref().is_some_and(|t| t.latex.is_some()) {
            return Some(match deckcraft_tex::lookup_shape(sh) {
                Some(deckcraft_tex::Lookup::Current(t, _) | deckcraft_tex::Lookup::Previous(t, _)) => {
                    t.height + t.depth + deckcraft_tex::vertical_insets(sh)
                }
                _ => x.h,
            });
        }
        match &sh.kind {
            ShapeKind::Table(t) => {
                let mut total = 0.0;
                for row in &t.rows {
                    let cell = row.cells.first()?;
                    let cs = Shape::table_cell(cell.text.clone());
                    let rect = deckcraft_geom::Rect::new(0.0, 0.0, x.w - 14.4, 10_000.0);
                    let h = deckcraft_text::fit_height(&ctx, &cs, &cell.text, rect, &deckcraft_text::NoFields) + 4.0;
                    total += h.max(20.0);
                }
                Some(total)
            }
            ShapeKind::Picture { .. } => Some(x.h),
            _ => {
                let body = sh.text.as_ref()?;
                let rect = deckcraft_render::shape_geometry(sh, x.w, 10_000.0).text_rect;
                Some(deckcraft_text::fit_height(&ctx, sh, body, rect, &deckcraft_text::NoFields))
            }
        }
    }

    pub fn finish(self) -> (Presentation, Vec<String>) {
        (self.doc, self.warnings)
    }
}

/// Whether `elems` show part of their text on later steps (`\pause`, `\item<2->`, `\only`…).
fn stepped(elems: &[Elem]) -> bool {
    elems.iter().any(|e| match e {
        Elem::Pause => true,
        Elem::Para { ov, .. } | Elem::Math { ov, .. } => !ov.spec.is_empty() || ov.pause,
        Elem::List { items, step, ov, .. } => *step || !ov.spec.is_empty() || items.iter().any(|i| !i.spec.is_empty() || stepped(&i.body)),
        _ => false,
    })
}

fn set_title(slide: &mut Slide, p: Paragraph) {
    if let Some(sh) = slide.shapes.iter_mut().find(|s| s.ph_type().is_some_and(PhType::is_title)) {
        sh.text = Some(TextBody { paragraphs: vec![p], ..Default::default() });
    }
}

fn para_ov(p: &mut Paragraph, ov: &Ov, pause: bool, items: &str) {
    if pause || !ov.spec.is_empty() || ov.only || !items.is_empty() {
        let o = p.overlay.get_or_insert_with(Overlay::default);
        o.pause |= pause || ov.pause;
        if !ov.spec.is_empty() {
            o.spec = ov.spec.clone();
        }
        o.only |= ov.only;
    }
}

fn apply_ov(sh: &mut Shape, ov: &Ov, pause: bool) {
    if pause || ov.pause || !ov.spec.is_empty() {
        let o = sh.overlay.get_or_insert_with(Overlay::default);
        o.pause |= pause || ov.pause;
        o.spec = ov.spec.clone();
        o.only = ov.only;
    }
}
