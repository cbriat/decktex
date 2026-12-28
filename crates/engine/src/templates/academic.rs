//! DeckTeX's academic talk designs, in the ways beamer talks are commonly laid out: a bar of
//! sections along the top, a side bar with the outline, a footer line of boxes, a progress line,
//! a plain serif page and a dark board. Each is our own drawing on one of our themes; the names
//! say what the design looks like. Positions are given for a 960 × 540 pt slide and scale with it.
//!
//! The section lists and the progress line are navigation shapes ([`deckcraft_model::nav`]) on
//! the master: every slide shows them filled in for itself. Footers use deck fields (the slide
//! count, the deck's title and author, the slide's section).

use std::sync::Arc;

use deckcraft_color::{ColorTransform, SchemeSlot};
use deckcraft_geom::Size;
use deckcraft_model::nav::{self, Nav};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::text::{Align, Anchor, BodyProps, Bullet, LevelStyle, ParaProps, Paragraph, Run, RunKind, RunProps, Spacing, TextBody};
use deckcraft_model::{Geom, LayoutType, PhType, Presentation, Shape};

use super::eeci::Builder;
use crate::Result;
use crate::cmd::bad;

type Rect = (f64, f64, f64, f64);

/// Colour `slot` of the theme.
fn slot(slot: SchemeSlot) -> ColorRef {
    ColorRef::scheme(slot)
}

/// Colour `slot` at `alpha` (0–1).
fn faded(s: SchemeSlot, alpha: f64) -> ColorRef {
    slot(s).with(ColorTransform::Alpha((alpha * 100_000.0).round() as i32))
}

/// Text at `size` pt in `colour`, bold when `bold`.
fn look(size: f64, bold: bool, colour: ColorRef) -> RunProps {
    RunProps { size: Some(size), bold: Some(bold), fill: Some(Fill::solid(colour)), ..Default::default() }
}

/// A first level without marker or indent, aligned `align`, in `run`'s look.
fn plain(align: Align, run: RunProps) -> LevelStyle {
    LevelStyle {
        para: ParaProps {
            align: Some(align),
            margin_left: Some(0.0),
            indent: Some(0.0),
            bullet: Some(Bullet::None),
            space_before: Some(Spacing::Pts(0.0)),
            line_spacing: Some(Spacing::Pct(0.9)),
            ..Default::default()
        },
        run,
    }
}

/// A run of `text`, or of field `field` when it starts with `@` (`@slidenum`, `@decktex.title`…).
fn run(text: &str, props: &RunProps) -> Run {
    match text.strip_prefix('@') {
        // Its saved text, shown where fields are not filled in (and kept by PowerPoint).
        Some(field) => {
            let text = match field {
                "slidenum" => "‹#›",
                "decktex.total" => "N",
                "decktex.title" => "Title of the talk",
                "decktex.author" => "Speaker",
                _ => "Section",
            };
            Run { text: text.into(), props: props.clone(), kind: RunKind::Field { field: field.into() } }
        }
        None => Run::with(text, props.clone()),
    }
}

impl Builder<'_> {
    /// A rectangle (`geom`, e.g. `rect` or `roundRect`) filled with `fill`, no outline.
    fn fill(&mut self, name: &str, geom: &str, (x, y, w, h): Rect, fill: ColorRef) -> Result<Shape> {
        Ok(Shape {
            id: self.id()?,
            name: name.into(),
            xfrm: Some(self.xfrm(x, y, w, h)),
            geom: Geom::preset(geom),
            fill: Some(Fill::solid(fill)),
            line: Some(Line::none()),
            ..Default::default()
        })
    }

    /// A line from (x, y), `w` long, `width` pt thick, in `colour`.
    fn rule(&mut self, name: &str, (x, y, w): (f64, f64, f64), width: f64, colour: ColorRef) -> Result<Shape> {
        Ok(Shape {
            id: self.id()?,
            name: name.into(),
            xfrm: Some(self.xfrm(x, y, w, 0.0)),
            geom: Geom::preset("line"),
            line: Some(Line::solid(colour, width)),
            ..Default::default()
        })
    }

    /// A text box of the design (not a placeholder): one paragraph per item of `lines`, each a list
    /// of runs ([`run`]), aligned `align` and anchored `anchor`, with no insets.
    fn label(&mut self, name: &str, rect: Rect, lines: &[&[&str]], props: &RunProps, (align, anchor): (Align, Anchor)) -> Result<Shape> {
        let paragraphs = lines
            .iter()
            .map(|runs| Paragraph {
                props: ParaProps { align: Some(align), ..Default::default() },
                runs: runs.iter().map(|t| run(t, props)).collect(),
                end_props: props.clone(),
                ..Default::default()
            })
            .collect();
        Ok(Shape {
            id: self.id()?,
            name: name.into(),
            xfrm: Some(self.xfrm(rect.0, rect.1, rect.2, rect.3)),
            geom: Geom::preset("rect"),
            text_box: true,
            text: Some(TextBody { body: tight(anchor), paragraphs, ..Default::default() }),
            ..Default::default()
        })
    }

    /// A navigation shape ([`Nav`]) over `rect`: the slide's section in `here`, the others in
    /// `other`, aligned `align` (a progress line is filled with `here`'s colour instead).
    fn navigation(&mut self, kind: Nav, rect: Rect, (here, other): (RunProps, RunProps), align: Align) -> Result<Shape> {
        let para = |text: &str, props: &RunProps| Paragraph {
            props: ParaProps {
                align: Some(align),
                space_before: Some(Spacing::Pts(if kind == Nav::Column { 6.0 } else { 0.0 })),
                ..Default::default()
            },
            runs: vec![Run::with(text, props.clone())],
            end_props: props.clone(),
            ..Default::default()
        };
        let mut shape = Shape {
            id: self.id()?,
            name: match kind {
                Nav::Row => "Section Bar",
                Nav::Column => "Section List",
                Nav::Progress => "Progress Line",
            }
            .into(),
            xfrm: Some(self.xfrm(rect.0, rect.1, rect.2, rect.3)),
            geom: Geom::preset("rect"),
            tags: vec![(nav::TAG.into(), kind.name().into())],
            ..Default::default()
        };
        if kind == Nav::Progress {
            shape.fill = here.fill.clone();
            shape.line = Some(Line::none());
        } else {
            shape.text_box = true;
            let anchor = if kind == Nav::Row { Anchor::Middle } else { Anchor::Top };
            shape.text = Some(TextBody {
                body: tight(anchor),
                paragraphs: vec![para("This slide's section", &here), para("Other sections", &other)],
                ..Default::default()
            });
        }
        Ok(shape)
    }
}

/// Body properties without insets or autofit, anchored `anchor`, wrapping.
fn tight(anchor: Anchor) -> BodyProps {
    BodyProps { anchor: Some(anchor), inset_l: Some(0.0), inset_r: Some(0.0), inset_t: Some(0.0), inset_b: Some(0.0), ..Default::default() }
}

/// How a design sets its titles, subtitles and lists, and where.
struct Look {
    /// The frame title: box, size, bold, alignment, colour.
    title: (Rect, f64, bool, Align, SchemeSlot),
    /// A subtitle line under the title on content slides: box and size (bold, in the title's colour).
    subtitle: Option<(Rect, f64)>,
    /// The content area.
    body: Rect,
    /// List text sizes by level, the marker, its colour and its size (share of the text's).
    list: ([f64; 3], &'static str, SchemeSlot, f64),
    /// The space between list items, in points.
    item_gap: f64,
}

/// What a design draws besides its placeholders.
struct Parts {
    /// On the master: under every slide's own shapes, title slide included unless it hides them.
    master: Vec<Shape>,
    /// On content slides only (title and content, two content, title only, blank).
    content: Vec<Shape>,
    /// The title slide's own shapes besides its title and subtitle, and whether it shows the master's.
    title_slide: (Vec<Shape>, bool),
    /// The title slide's title and subtitle boxes and looks.
    title_boxes: ((Rect, LevelStyle, Anchor), (Rect, LevelStyle, Anchor)),
    /// A section's first slide: its own shapes, and the title box and look.
    section: (Vec<Shape>, (Rect, LevelStyle, Anchor)),
}

/// Copies of `shapes` with fresh ids (one design graphic on several layouts).
fn copies(b: &mut Builder, shapes: &[Shape]) -> Result<Vec<Shape>> {
    shapes.iter().map(|s| Ok(Shape { id: b.id()?, ..s.clone() })).collect()
}

/// Gives the deck being built in `b` the master styles and layouts of `look` and `parts`.
fn finish(b: &mut Builder, look: &Look, parts: Parts) -> Result<()> {
    let ((tx, ty, tw, th), title_size, title_bold, title_align, title_colour) = look.title;
    let (bx, by, bw, bh) = look.body;
    let gap = 24.0;
    let half = (bw - gap) / 2.0;
    let title = |b: &mut Builder| b.placeholder("Title", (PhType::Title, 0), (tx, ty, tw, th), LevelStyle::default(), Anchor::Bottom, "");
    let subtitle = |b: &mut Builder| -> Result<Vec<Shape>> {
        let Some((rect, size)) = look.subtitle else { return Ok(Vec::new()) };
        let level = plain(title_align, RunProps { font: Some("+mj-lt".into()), ..look_of(size, true, slot(title_colour)) });
        Ok(vec![b.placeholder("Subtitle", (PhType::Body, 13), rect, level, Anchor::Top, "Click to add a subtitle")?])
    };
    let content = |b: &mut Builder, name: &str, idx: u32, x: f64, w: f64| {
        b.placeholder(name, (PhType::Obj, idx), (x, by, w, bh), LevelStyle::default(), Anchor::Top, "")
    };
    let mut layouts = Vec::new();
    {
        let (shapes, show_master) = parts.title_slide;
        let ((r1, l1, a1), (r2, l2, a2)) = parts.title_boxes;
        let mut v = shapes;
        v.push(b.placeholder("Title", (PhType::CtrTitle, 0), r1, l1, a1, "")?);
        v.push(b.placeholder("Subtitle", (PhType::SubTitle, 1), r2, l2, a2, "Speaker, institution, event and date")?);
        let mut l = b.layout("Title Slide", LayoutType::Title, v)?;
        l.show_master_shapes = show_master;
        layouts.push(l);
    }
    {
        let mut v = vec![title(b)?];
        v.extend(subtitle(b)?);
        v.push(content(b, "Content", 1, bx, bw)?);
        v.extend(copies(b, &parts.content)?);
        layouts.push(b.layout("Title and Content", LayoutType::TitleAndContent, v)?);
    }
    {
        let mut v = vec![title(b)?];
        v.extend(subtitle(b)?);
        v.push(content(b, "Left Content", 1, bx, half)?);
        v.push(content(b, "Right Content", 2, bx + half + gap, half)?);
        v.extend(copies(b, &parts.content)?);
        layouts.push(b.layout("Two Content", LayoutType::TwoContent, v)?);
    }
    {
        let mut v = vec![title(b)?];
        v.extend(copies(b, &parts.content)?);
        layouts.push(b.layout("Title Only", LayoutType::TitleOnly, v)?);
    }
    {
        let (shapes, (rect, level, anchor)) = parts.section;
        let mut v = shapes;
        let align = level.para.align.unwrap_or(Align::Left);
        v.push(b.placeholder("Title", (PhType::Title, 0), rect, level, anchor, "")?);
        let about = plain(align, RunProps { size: Some(18.0), ..Default::default() });
        let (x, y, w, h) = rect;
        v.push(b.placeholder("Text", (PhType::Body, 1), (x, y + h + 12.0, w, 60.0), about, Anchor::Top, "What this part covers")?);
        layouts.push(b.layout("Section Header", LayoutType::SectionHeader, v)?);
    }
    {
        let v = copies(b, &parts.content)?;
        layouts.push(b.layout("Blank", LayoutType::Blank, v)?);
    }
    let body_box = b.xfrm(bx, by, bw, bh);
    let title_box = b.xfrm(tx, ty, tw, th);
    let master = Arc::make_mut(b.doc.masters.first_mut().ok_or_else(|| bad("file.new", "the deck has no master"))?);
    master.title_style.set(
        0,
        LevelStyle {
            para: ParaProps { align: Some(title_align), line_spacing: Some(Spacing::Pct(0.9)), ..Default::default() },
            run: look_of(title_size, title_bold, slot(title_colour)),
        },
    );
    let (sizes, marker, marker_colour, marker_size) = look.list;
    for level in 0..5 {
        if let Some(style) = master.body_style.levels.get_mut(level).and_then(Option::as_mut) {
            let size = sizes[level.min(2)];
            style.run.size = Some(size);
            style.para.margin_left = Some(18.0 + 22.0 * level as f64);
            style.para.indent = Some(-18.0);
            style.para.bullet = Some(Bullet::Char { char: marker.into() });
            style.para.bullet_color = Some(slot(marker_colour));
            style.para.bullet_size = Some(marker_size);
            style.para.space_before = Some(Spacing::Pts(look.item_gap));
        }
    }
    for s in &mut master.shapes {
        match s.ph_type() {
            Some(PhType::Title) => s.xfrm = Some(title_box),
            Some(PhType::Body) => s.xfrm = Some(body_box),
            _ => {}
        }
    }
    let at_back = master.shapes.iter().position(|s| s.ph.is_some()).unwrap_or(0);
    for (i, shape) in parts.master.into_iter().enumerate() {
        master.shapes.insert(at_back + i, shape);
    }
    master.layouts = layouts;
    Ok(())
}

fn look_of(size: f64, bold: bool, colour: ColorRef) -> RunProps {
    look(size, bold, colour)
}

/// A builder for a new deck of size `size`.
fn builder(doc: &mut Presentation, size: Size) -> Builder<'_> {
    Builder { doc, sx: size.width / 960.0, sy: size.height / 540.0 }
}

/// Section Bar: the deck's sections in a dark band along the top, the slide's own in white;
/// titles on the right in the main colour over a thin rule; the speaker and the slide count in
/// a small footer.
pub(super) fn section_bar(doc: &mut Presentation, size: Size) -> Result<()> {
    let mut b = builder(doc, size);
    let master = vec![
        b.fill("Band", "rect", (0.0, 0.0, 960.0, 22.0), slot(SchemeSlot::Dk2))?,
        b.navigation(
            Nav::Row,
            (12.0, 0.0, 936.0, 22.0),
            (look(10.0, true, slot(SchemeSlot::Bg1)), look(10.0, false, faded(SchemeSlot::Bg1, 0.55))),
            Align::Center,
        )?,
        b.fill("Strip", "rect", (0.0, 22.0, 960.0, 16.0), slot(SchemeSlot::Accent4))?,
        b.label(
            "Talk Title",
            (16.0, 22.0, 928.0, 16.0),
            &[&["@decktex.title"]],
            &look(9.0, false, faded(SchemeSlot::Bg1, 0.8)),
            (Align::Left, Anchor::Middle),
        )?,
    ];
    let foot = look(10.0, false, slot(SchemeSlot::Tx1));
    let content = vec![
        b.rule("Title Rule", (40.0, 96.0, 880.0), 0.75, slot(SchemeSlot::Tx1))?,
        b.label("Speaker", (40.0, 514.0, 500.0, 16.0), &[&["@decktex.author"]], &foot, (Align::Left, Anchor::Middle))?,
        b.label("Slide Count", (760.0, 514.0, 160.0, 16.0), &[&["@slidenum", "/", "@decktex.total"]], &foot, (Align::Right, Anchor::Middle))?,
    ];
    let title_slide = vec![];
    let section_level = plain(Align::Center, look(32.0, true, slot(SchemeSlot::Accent1)));
    let parts = Parts {
        master,
        content,
        title_slide: (title_slide, true),
        title_boxes: (
            ((80.0, 130.0, 800.0, 120.0), plain(Align::Center, look(30.0, true, slot(SchemeSlot::Accent1))), Anchor::Bottom),
            ((80.0, 280.0, 800.0, 140.0), plain(Align::Center, look(18.0, false, slot(SchemeSlot::Tx1))), Anchor::Top),
        ),
        section: (vec![], ((80.0, 190.0, 800.0, 70.0), section_level, Anchor::Bottom)),
    };
    let look = Look {
        title: ((40.0, 48.0, 880.0, 44.0), 26.0, true, Align::Right, SchemeSlot::Accent1),
        subtitle: None,
        body: (48.0, 116.0, 864.0, 380.0),
        list: ([20.0, 17.0, 15.0], "▸", SchemeSlot::Accent1, 0.9),
        item_gap: 8.0,
    };
    finish(&mut b, &look, parts)
}

/// Serif Seminar: a white page set in Latin Modern Roman; large bold titles with a bold subtitle
/// line under them, small triangle markers, the slide number centred at the foot.
pub(super) fn serif_seminar(doc: &mut Presentation, size: Size) -> Result<()> {
    let mut b = builder(doc, size);
    let number = look(9.0, true, slot(SchemeSlot::Tx1));
    let content = vec![b.label("Slide Number", (440.0, 512.0, 80.0, 16.0), &[&["@slidenum"]], &number, (Align::Center, Anchor::Middle))?];
    let parts = Parts {
        master: vec![],
        content,
        title_slide: (vec![], true),
        title_boxes: (
            ((48.0, 120.0, 864.0, 150.0), plain(Align::Left, look(48.0, false, slot(SchemeSlot::Tx1))), Anchor::Bottom),
            ((48.0, 286.0, 864.0, 120.0), plain(Align::Left, look(20.0, true, slot(SchemeSlot::Tx1))), Anchor::Top),
        ),
        section: (vec![], ((48.0, 200.0, 864.0, 80.0), plain(Align::Left, look(44.0, true, slot(SchemeSlot::Tx1))), Anchor::Bottom)),
    };
    let look = Look {
        title: ((48.0, 20.0, 864.0, 52.0), 40.0, true, Align::Left, SchemeSlot::Tx1),
        subtitle: Some(((50.0, 84.0, 862.0, 28.0), 20.0)),
        body: (48.0, 140.0, 864.0, 360.0),
        list: ([20.0, 18.0, 16.0], "‣", SchemeSlot::Tx1, 0.9),
        item_gap: 14.0,
    };
    finish(&mut b, &look, parts)
}

/// Sidebar: a band in the main colour down the left with the talk's title, its sections (the
/// slide's own in white, the others paler) and the speaker; titles in the main colour beside it.
pub(super) fn sidebar(doc: &mut Presentation, size: Size) -> Result<()> {
    let mut b = builder(doc, size);
    let white = |size: f64, bold: bool, alpha: f64| look(size, bold, faded(SchemeSlot::Bg1, alpha));
    let content = vec![
        b.fill("Side Bar", "rect", (0.0, 0.0, 176.0, 540.0), slot(SchemeSlot::Accent1))?,
        b.label("Talk Title", (16.0, 22.0, 146.0, 70.0), &[&["@decktex.title"]], &white(12.0, true, 1.0), (Align::Left, Anchor::Top))?,
        b.rule("Side Rule", (16.0, 100.0, 144.0), 0.75, faded(SchemeSlot::Bg1, 0.6))?,
        b.navigation(Nav::Column, (16.0, 108.0, 146.0, 340.0), (white(11.0, true, 1.0), white(11.0, false, 0.6)), Align::Left)?,
        b.label("Speaker", (16.0, 470.0, 146.0, 30.0), &[&["@decktex.author"]], &white(9.0, false, 0.85), (Align::Left, Anchor::Bottom))?,
        b.label(
            "Slide Number",
            (16.0, 506.0, 146.0, 16.0),
            &[&["@slidenum", " / ", "@decktex.total"]],
            &white(9.0, false, 0.85),
            (Align::Left, Anchor::Middle),
        )?,
        b.rule("Title Rule", (200.0, 84.0, 730.0), 1.5, slot(SchemeSlot::Accent2))?,
    ];
    let title_slide = vec![
        b.fill("Side Bar", "rect", (0.0, 0.0, 176.0, 540.0), slot(SchemeSlot::Accent1))?,
        b.rule("Title Rule", (220.0, 300.0, 680.0), 2.0, slot(SchemeSlot::Accent2))?,
    ];
    let parts = Parts {
        master: vec![],
        content,
        title_slide: (title_slide, true),
        title_boxes: (
            ((220.0, 120.0, 680.0, 168.0), plain(Align::Left, look(34.0, true, slot(SchemeSlot::Accent1))), Anchor::Bottom),
            ((220.0, 316.0, 680.0, 140.0), plain(Align::Left, look(18.0, false, slot(SchemeSlot::Tx1))), Anchor::Top),
        ),
        section: (
            vec![b.fill("Side Bar", "rect", (0.0, 0.0, 176.0, 540.0), slot(SchemeSlot::Accent1))?],
            ((220.0, 190.0, 680.0, 80.0), plain(Align::Left, look(32.0, true, slot(SchemeSlot::Accent1))), Anchor::Bottom),
        ),
    };
    let look = Look {
        title: ((200.0, 28.0, 730.0, 48.0), 26.0, true, Align::Left, SchemeSlot::Accent1),
        subtitle: None,
        body: (204.0, 104.0, 722.0, 400.0),
        list: ([19.0, 16.0, 14.0], "■", SchemeSlot::Accent2, 0.7),
        item_gap: 8.0,
    };
    finish(&mut b, &look, parts)
}

/// Info Footer: titles in white on a rounded band in the main colour; along the foot three boxes
/// in three shades of it, with the speaker, the talk's title, and the section with the slide count.
pub(super) fn info_footer(doc: &mut Presentation, size: Size) -> Result<()> {
    let mut b = builder(doc, size);
    let shade = |lum: i32, off: i32| {
        let c = slot(SchemeSlot::Accent1).with(ColorTransform::LumMod(lum));
        if off > 0 { c.with(ColorTransform::LumOff(off)) } else { c }
    };
    let white = look(10.0, false, slot(SchemeSlot::Bg1));
    let dark = look(10.0, false, slot(SchemeSlot::Tx1));
    let foot = vec![
        b.fill("Footer Left", "rect", (0.0, 520.0, 320.0, 20.0), shade(75_000, 0))?,
        b.label("Speaker", (12.0, 520.0, 300.0, 20.0), &[&["@decktex.author"]], &white, (Align::Center, Anchor::Middle))?,
        b.fill("Footer Middle", "rect", (320.0, 520.0, 320.0, 20.0), slot(SchemeSlot::Accent1))?,
        b.label("Talk Title", (332.0, 520.0, 296.0, 20.0), &[&["@decktex.title"]], &white, (Align::Center, Anchor::Middle))?,
        b.fill("Footer Right", "rect", (640.0, 520.0, 320.0, 20.0), shade(20_000, 80_000))?,
        b.label("Section", (652.0, 520.0, 200.0, 20.0), &[&["@decktex.section"]], &dark, (Align::Left, Anchor::Middle))?,
        b.label("Slide Count", (850.0, 520.0, 98.0, 20.0), &[&["@slidenum", " / ", "@decktex.total"]], &dark, (Align::Right, Anchor::Middle))?,
    ];
    let mut content = vec![b.fill("Title Band", "roundRect", (20.0, 14.0, 920.0, 50.0), slot(SchemeSlot::Accent1))?];
    content.extend(copies(&mut b, &foot)?);
    let title_slide = vec![b.fill("Title Box", "roundRect", (100.0, 120.0, 760.0, 150.0), slot(SchemeSlot::Accent1))?];
    let parts = Parts {
        master: vec![],
        content,
        title_slide: (title_slide, true),
        title_boxes: (
            ((124.0, 134.0, 712.0, 122.0), plain(Align::Center, look(30.0, true, slot(SchemeSlot::Bg1))), Anchor::Middle),
            ((100.0, 300.0, 760.0, 140.0), plain(Align::Center, look(18.0, false, slot(SchemeSlot::Tx1))), Anchor::Top),
        ),
        section: (foot, ((100.0, 190.0, 760.0, 80.0), plain(Align::Center, look(32.0, true, slot(SchemeSlot::Accent1))), Anchor::Bottom)),
    };
    let look = Look {
        title: ((40.0, 18.0, 880.0, 42.0), 24.0, true, Align::Left, SchemeSlot::Bg1),
        subtitle: None,
        body: (48.0, 92.0, 864.0, 410.0),
        list: ([19.0, 16.0, 14.0], "•", SchemeSlot::Accent2, 1.0),
        item_gap: 8.0,
    };
    finish(&mut b, &look, parts)
}

/// Progress Line: a quiet white page; under each title a thin grey track with a line in the main
/// colour growing along it as the talk goes on; the slide number small at the foot.
pub(super) fn progress_line(doc: &mut Presentation, size: Size) -> Result<()> {
    let mut b = builder(doc, size);
    let accent = look(1.0, false, slot(SchemeSlot::Accent1));
    let track = |b: &mut Builder, (x, y, w): (f64, f64, f64)| -> Result<Vec<Shape>> {
        Ok(vec![
            b.fill("Track", "rect", (x, y, w, 3.0), slot(SchemeSlot::Bg2))?,
            b.navigation(Nav::Progress, (x, y, w, 3.0), (accent.clone(), accent.clone()), Align::Left)?,
        ])
    };
    let mut content = track(&mut b, (40.0, 82.0, 880.0))?;
    let number = look(10.0, false, slot(SchemeSlot::Tx2));
    content.push(b.label(
        "Slide Number",
        (800.0, 510.0, 120.0, 16.0),
        &[&["@slidenum", " / ", "@decktex.total"]],
        &number,
        (Align::Right, Anchor::Middle),
    )?);
    let title_slide = vec![b.fill("Title Line", "rect", (80.0, 290.0, 120.0, 4.0), slot(SchemeSlot::Accent1))?];
    let parts = Parts {
        master: vec![],
        content,
        title_slide: (title_slide, true),
        title_boxes: (
            ((80.0, 120.0, 800.0, 160.0), plain(Align::Left, look(36.0, true, slot(SchemeSlot::Tx1))), Anchor::Bottom),
            ((80.0, 310.0, 800.0, 140.0), plain(Align::Left, look(18.0, false, slot(SchemeSlot::Tx2))), Anchor::Top),
        ),
        section: (
            track(&mut b, (80.0, 282.0, 800.0))?,
            ((80.0, 190.0, 800.0, 84.0), plain(Align::Left, look(32.0, true, slot(SchemeSlot::Tx1))), Anchor::Bottom),
        ),
    };
    let look = Look {
        title: ((40.0, 26.0, 880.0, 48.0), 26.0, true, Align::Left, SchemeSlot::Tx1),
        subtitle: None,
        body: (44.0, 108.0, 872.0, 390.0),
        list: ([19.0, 16.0, 14.0], "•", SchemeSlot::Accent1, 1.0),
        item_gap: 9.0,
    };
    finish(&mut b, &look, parts)
}

/// Chalkboard: a dark board, titles in chalk yellow over a faint chalk line, light text with
/// dash markers.
pub(super) fn chalkboard(doc: &mut Presentation, size: Size) -> Result<()> {
    let mut b = builder(doc, size);
    let number = look(10.0, false, faded(SchemeSlot::Tx1, 0.6));
    let content = vec![
        b.rule("Chalk Line", (40.0, 86.0, 880.0), 1.0, faded(SchemeSlot::Accent1, 0.5))?,
        b.label("Slide Number", (800.0, 510.0, 120.0, 16.0), &[&["@slidenum"]], &number, (Align::Right, Anchor::Middle))?,
    ];
    let title_slide = vec![b.rule("Chalk Line", (80.0, 296.0, 800.0), 1.5, faded(SchemeSlot::Accent1, 0.6))?];
    let parts = Parts {
        master: vec![],
        content,
        title_slide: (title_slide, true),
        title_boxes: (
            ((80.0, 120.0, 800.0, 160.0), plain(Align::Left, look(38.0, true, slot(SchemeSlot::Accent1))), Anchor::Bottom),
            ((80.0, 316.0, 800.0, 140.0), plain(Align::Left, look(18.0, false, slot(SchemeSlot::Tx1))), Anchor::Top),
        ),
        section: (vec![], ((80.0, 200.0, 800.0, 80.0), plain(Align::Left, look(34.0, true, slot(SchemeSlot::Accent1))), Anchor::Bottom)),
    };
    let look = Look {
        title: ((40.0, 28.0, 880.0, 50.0), 28.0, true, Align::Left, SchemeSlot::Accent1),
        subtitle: None,
        body: (44.0, 110.0, 872.0, 390.0),
        list: ([20.0, 17.0, 15.0], "–", SchemeSlot::Accent1, 1.0),
        item_gap: 10.0,
    };
    finish(&mut b, &look, parts)
}
