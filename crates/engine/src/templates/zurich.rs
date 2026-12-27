//! The Zurich design: DeckTeX's talk layout in the corporate beamer look many Swiss university
//! talks use. A band in the main colour runs along the top of every slide, its two ends turned down;
//! frame titles are bold and black under it, list items have square markers in the main colour,
//! and a small footer line carries the speaker and event on the left, the slide number on the right.
//! The title slide has a picture under the band and a panel in the main colour below it, with the
//! title and the speaker's lines in white. Drawn anew (no logo, no picture of another design).
//! Positions are given for a 960 × 540 pt slide and scale with it.

use std::sync::Arc;

use deckcraft_color::{ColorTransform, SchemeSlot};
use deckcraft_geom::Size;
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::text::{Align, Anchor, Bullet, LevelStyle, ParaProps, Paragraph, Run, RunKind, RunProps, Spacing};
use deckcraft_model::{Geom, LayoutType, PhType, Presentation, Shape};

use super::eeci::Builder;
use crate::Result;
use crate::cmd::bad;

/// Where things go on a 960 × 540 pt slide.
mod at {
    /// The band along the top, and its ends turned down: (x, y, w, h).
    pub const BAND: (f64, f64, f64, f64) = (14.0, 12.0, 931.0, 35.0);
    pub const END_W: f64 = 18.0;
    pub const END_H: f64 = 13.0;
    /// Text starts here on content slides.
    pub const LEFT: f64 = 54.0;
    pub const TITLE: (f64, f64, f64) = (55.0, 852.0, 32.0);
    /// The content area: (x, y, w, h); list markers start at its left edge.
    pub const BODY: (f64, f64, f64, f64) = (50.0, 112.0, 856.0, 392.0);
    pub const GAP: f64 = 24.0;
    /// The title slide's picture and the panel under it: (y, h); both span `PANEL_X`, `PANEL_W`.
    pub const PICTURE: (f64, f64) = (47.0, 223.0);
    pub const PANEL: (f64, f64) = (270.0, 221.0);
    pub const PANEL_X: f64 = 32.0;
    pub const PANEL_W: f64 = 895.0;
    /// The footer line's baseline box.
    pub const FOOT: (f64, f64) = (522.0, 16.0);
}

impl Builder<'_> {
    /// A rectangle filled with `fill`, no outline.
    fn panel(&mut self, name: &str, (x, y, w, h): (f64, f64, f64, f64), fill: ColorRef) -> Result<Shape> {
        Ok(Shape {
            id: self.id()?,
            name: name.into(),
            xfrm: Some(self.xfrm(x, y, w, h)),
            geom: Geom::preset("rect"),
            fill: Some(Fill::solid(fill)),
            line: Some(Line::none()),
            ..Default::default()
        })
    }

    /// The band along the top and its two turned-down ends, in the main colour.
    fn band(&mut self) -> Result<Vec<Shape>> {
        let (x, y, w, h) = at::BAND;
        let main = ColorRef::scheme(SchemeSlot::Accent1);
        Ok(vec![
            self.panel("Band", (x, y, w, h), main.clone())?,
            self.panel("Band Left End", (x, y + h, at::END_W, at::END_H), main.clone())?,
            self.panel("Band Right End", (x + w - at::END_W, y + h, at::END_W, at::END_H), main)?,
        ])
    }

    /// The footer line: its text on the left, the slide number on the right, small and black.
    fn foot(&mut self) -> Result<Vec<Shape>> {
        let (y, h) = at::FOOT;
        let level = |align| LevelStyle {
            para: ParaProps { align: Some(align), ..Default::default() },
            run: RunProps { size: Some(11.0), fill: Some(Fill::solid(ColorRef::scheme(SchemeSlot::Tx1))), ..Default::default() },
        };
        let footer = self.placeholder("Footer", (PhType::Footer, 11), (34.0, y, 560.0, h), level(Align::Left), Anchor::Bottom, "")?;
        let mut number = self.placeholder("Slide Number", (PhType::SlideNum, 12), (846.0, y, 78.0, h), level(Align::Right), Anchor::Bottom, "")?;
        if let Some(t) = number.text.as_mut() {
            t.paragraphs = vec![Paragraph {
                runs: vec![Run { text: "‹#›".into(), props: RunProps::default(), kind: RunKind::Field { field: "slidenum".into() } }],
                ..Default::default()
            }];
        }
        Ok(vec![footer, number])
    }

    fn content(&mut self, name: &str, idx: u32, x: f64, w: f64) -> Result<Shape> {
        let (_, y, _, h) = at::BODY;
        self.placeholder(name, (PhType::Obj, idx), (x, y, w, h), LevelStyle::default(), Anchor::Top, "")
    }

    fn title(&mut self) -> Result<Shape> {
        let (y, w, h) = at::TITLE;
        self.placeholder("Title", (PhType::Title, 0), (at::LEFT, y, w, h), LevelStyle::default(), Anchor::Top, "")
    }
}

/// White text, no marker, at `size` pt (bold when `bold`).
fn white(size: f64, bold: bool) -> LevelStyle {
    LevelStyle {
        para: ParaProps {
            align: Some(Align::Left),
            margin_left: Some(0.0),
            indent: Some(0.0),
            bullet: Some(Bullet::None),
            space_before: Some(Spacing::Pts(0.0)),
            ..Default::default()
        },
        run: RunProps { size: Some(size), bold: Some(bold), fill: Some(Fill::solid(ColorRef::scheme(SchemeSlot::Bg1))), ..Default::default() },
    }
}

/// Gives `doc` (a new deck on the Zurich theme, slide size `size`) the Zurich master and layouts.
pub(super) fn apply(doc: &mut Presentation, size: Size) -> Result<()> {
    let (sx, sy) = (size.width / 960.0, size.height / 540.0);
    let mut b = Builder { doc, sx, sy };
    let (bx, by, bw, bh) = at::BODY;
    let half = (bw - at::GAP) / 2.0;
    let band = b.band()?;

    // Title slide: a picture under the band, the panel below it with the title and the speaker.
    let title_slide = {
        let (py, ph) = at::PICTURE;
        let (ny, nh) = at::PANEL;
        let (x, w) = (at::PANEL_X, at::PANEL_W);
        // Behind the picture until one is put there: the main colour, darker.
        let shade = ColorRef::scheme(SchemeSlot::Accent1).with(ColorTransform::LumMod(50000));
        let behind = b.panel("Picture Ground", (x, py, w, ph), shade)?;
        let picture = b.placeholder("Picture", (PhType::Picture, 13), (x, py, w, ph), LevelStyle::default(), Anchor::Middle, "")?;
        let panel = b.panel("Panel", (x, ny, w, nh), ColorRef::scheme(SchemeSlot::Accent1))?;
        let title = b.placeholder("Title", (PhType::CtrTitle, 0), (x + 4.0, ny + 44.0, w - 8.0, 52.0), white(21.0, true), Anchor::Bottom, "")?;
        let subtitle = b.placeholder(
            "Subtitle",
            (PhType::SubTitle, 1),
            (x + 4.0, ny + 116.0, w - 8.0, 96.0),
            white(16.0, false),
            Anchor::Top,
            "Speaker, institution, event and date",
        )?;
        // (The subtitle before the picture: text given for the slide goes to the first box that takes it.)
        b.layout("Title Slide", LayoutType::Title, vec![behind, panel, title, subtitle, picture])?
    };
    let content = {
        let mut v = vec![b.title()?, b.content("Content", 1, bx, bw)?];
        v.extend(b.foot()?);
        b.layout("Title and Content", LayoutType::TitleAndContent, v)?
    };
    let two = {
        let mut v = vec![b.title()?, b.content("Left Content", 1, bx, half)?, b.content("Right Content", 2, bx + half + at::GAP, half)?];
        v.extend(b.foot()?);
        b.layout("Two Content", LayoutType::TwoContent, v)?
    };
    let title_only = {
        let mut v = vec![b.title()?];
        v.extend(b.foot()?);
        b.layout("Title Only", LayoutType::TitleOnly, v)?
    };
    // A section's first slide: its name large in the main colour, a line about it under that.
    let section = {
        let level = LevelStyle {
            run: RunProps { size: Some(30.0), fill: Some(Fill::solid(ColorRef::scheme(SchemeSlot::Accent1))), ..Default::default() },
            ..Default::default()
        };
        let title = b.placeholder("Title", (PhType::Title, 0), (at::LEFT, 190.0, bw, 80.0), level, Anchor::Bottom, "")?;
        let about = LevelStyle {
            para: ParaProps { margin_left: Some(0.0), indent: Some(0.0), bullet: Some(Bullet::None), ..Default::default() },
            run: RunProps { size: Some(18.0), ..Default::default() },
        };
        let text = b.placeholder("Text", (PhType::Body, 1), (at::LEFT, 282.0, bw, 60.0), about, Anchor::Top, "What this part covers")?;
        let mut v = vec![title, text];
        v.extend(b.foot()?);
        b.layout("Section Header", LayoutType::SectionHeader, v)?
    };
    let blank = {
        let v = b.foot()?;
        b.layout("Blank", LayoutType::Blank, v)?
    };
    let layouts = vec![title_slide, content, two, title_only, section, blank];
    let body_box = b.xfrm(bx, by, bw, bh);
    let title_box = b.xfrm(at::LEFT, at::TITLE.0, at::TITLE.1, at::TITLE.2);

    let master = Arc::make_mut(b.doc.masters.first_mut().ok_or_else(|| bad("file.new", "the deck has no master"))?);
    // Frame titles: bold, black, left.
    master.title_style.set(
        0,
        LevelStyle {
            para: ParaProps { align: Some(Align::Left), line_spacing: Some(Spacing::Pct(0.9)), ..Default::default() },
            run: RunProps { size: Some(22.0), bold: Some(true), fill: Some(Fill::solid(ColorRef::scheme(SchemeSlot::Tx1))), ..Default::default() },
        },
    );
    // Lists: square markers in the main colour, 17 pt items, then 15 and 14, a little space between;
    // each level's text 16 pt right of its marker.
    for (level, size) in [(0, 17.0), (1, 15.0), (2, 14.0), (3, 14.0), (4, 14.0)] {
        if let Some(style) = master.body_style.levels.get_mut(level).and_then(Option::as_mut) {
            style.run.size = Some(size);
            style.para.margin_left = Some(16.0 + 20.0 * level as f64);
            style.para.indent = Some(-16.0);
            style.para.bullet = Some(Bullet::Char { char: "■".into() });
            style.para.bullet_color = Some(ColorRef::scheme(SchemeSlot::Accent1));
            style.para.bullet_size = Some(0.8);
            style.para.space_before = Some(Spacing::Pts(8.0));
        }
    }
    for s in &mut master.shapes {
        match s.ph_type() {
            Some(PhType::Title) => s.xfrm = Some(title_box),
            Some(PhType::Body) => s.xfrm = Some(body_box),
            _ => {}
        }
    }
    // The band is on every slide: the master draws it, under the layouts' shapes.
    let at_back = master.shapes.iter().position(|s| s.ph.is_some()).unwrap_or(0);
    for (i, shape) in band.into_iter().enumerate() {
        master.shapes.insert(at_back + i, shape);
    }
    master.layouts = layouts;
    Ok(())
}
