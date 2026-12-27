//! The EECI design: DeckTeX's lecture layout, made after the EECI course slides. Each content slide
//! has a header (a deep blue title, a light blue subtitle under it, and a thin bar across the slide)
//! over a main window; the title slide sets a larger title and subtitle under a short line, with a
//! picture across its lower half. Positions are given for a 960 × 540 pt slide and scale with it.

use std::sync::Arc;

use deckcraft_color::SchemeSlot;
use deckcraft_geom::{Size, Xfrm};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::text::{
    Align, Anchor, AutoFit, BodyProps, Bullet, LevelStyle, ListStyle, ParaProps, Paragraph, Run, RunKind, RunProps, Spacing, TextBody,
};
use deckcraft_model::{Geom, Layout, LayoutId, LayoutType, PhType, Placeholder, Presentation, Shape, ShapeId};

use crate::Result;
use crate::cmd::{NO_ID_SPACE, bad};

/// Where things go on a 960 × 540 pt slide.
mod at {
    /// Left margin of the header and the main window.
    pub const LEFT: f64 = 34.9;
    pub const TITLE: (f64, f64, f64) = (31.9, 666.8, 24.7);
    pub const SUBTITLE: (f64, f64, f64) = (61.7, 666.8, 20.2);
    /// The bar under the header, across the slide.
    pub const BAR_Y: f64 = 90.6;
    /// The main window, under the bar.
    pub const WINDOW: (f64, f64, f64) = (108.0, 890.3, 392.0);
    pub const GAP: f64 = 16.0;
}

pub(super) struct Builder<'a> {
    pub(super) doc: &'a mut Presentation,
    pub(super) sx: f64,
    pub(super) sy: f64,
}

impl Builder<'_> {
    pub(super) fn id(&mut self) -> Result<ShapeId> {
        self.doc.alloc_id().map(ShapeId).ok_or_else(|| bad("file.new", NO_ID_SPACE))
    }

    pub(super) fn xfrm(&self, x: f64, y: f64, w: f64, h: f64) -> Xfrm {
        Xfrm::new(x * self.sx, y * self.sy, w * self.sx, h * self.sy)
    }

    /// A placeholder (`kind` and `idx`) with its own first-level style and, when given, its prompt.
    pub(super) fn placeholder(
        &mut self,
        name: &str,
        (kind, idx): (PhType, u32),
        rect: (f64, f64, f64, f64),
        level: LevelStyle,
        anchor: Anchor,
        prompt: &str,
    ) -> Result<Shape> {
        let mut list_style = ListStyle::default();
        list_style.set(0, level);
        let paragraphs = if prompt.is_empty() { vec![] } else { vec![Paragraph::new(prompt)] };
        Ok(Shape {
            id: self.id()?,
            name: name.into(),
            xfrm: Some(self.xfrm(rect.0, rect.1, rect.2, rect.3)),
            ph: Some(Placeholder { kind, idx, has_custom_prompt: !prompt.is_empty(), ..Default::default() }),
            text: Some(TextBody {
                latex: None,
                body: BodyProps {
                    anchor: Some(anchor),
                    autofit: Some(AutoFit::Shrink { font_scale: Some(1.0), line_reduction: 0.0 }),
                    inset_l: Some(0.0),
                    inset_r: Some(0.0),
                    inset_t: Some(0.0),
                    inset_b: Some(0.0),
                    ..Default::default()
                },
                list_style,
                paragraphs,
            }),
            ..Default::default()
        })
    }

    /// A black line from (x, y), `w` long, `width` pt thick.
    fn line(&mut self, name: &str, x: f64, y: f64, w: f64, width: f64) -> Result<Shape> {
        Ok(Shape {
            id: self.id()?,
            name: name.into(),
            xfrm: Some(self.xfrm(x, y, w, 0.0)),
            geom: Geom::preset("line"),
            line: Some(Line::solid(ColorRef::scheme(SchemeSlot::Tx1), width)),
            ..Default::default()
        })
    }

    pub(super) fn slide_number(&mut self) -> Result<Shape> {
        let level = LevelStyle {
            para: ParaProps { align: Some(Align::Right), ..Default::default() },
            run: RunProps { size: Some(8.0), fill: Some(Fill::solid(ColorRef::scheme(SchemeSlot::Tx2))), ..Default::default() },
        };
        let mut s = self.placeholder("Slide Number", (PhType::SlideNum, 12), (880.0, 514.0, 60.0, 14.0), level, Anchor::Middle, "")?;
        if let Some(t) = s.text.as_mut() {
            t.paragraphs = vec![Paragraph {
                runs: vec![Run { text: "‹#›".into(), props: RunProps::default(), kind: RunKind::Field { field: "slidenum".into() } }],
                ..Default::default()
            }];
        }
        Ok(s)
    }

    /// Title, subtitle and bar: the header of every content slide.
    fn header(&mut self) -> Result<Vec<Shape>> {
        let (ty, tw, th) = at::TITLE;
        let title = self.placeholder("Title", (PhType::Title, 0), (at::LEFT, ty, tw, th), LevelStyle::default(), Anchor::Bottom, "")?;
        let (sy, sw, sh) = at::SUBTITLE;
        let subtitle =
            self.placeholder("Subtitle", (PhType::Body, 13), (at::LEFT, sy, sw, sh), subtitle_level(16.0), Anchor::Top, "Click to add a subtitle")?;
        let bar = self.line("Bar", 0.0, at::BAR_Y, 960.0, 0.25)?;
        Ok(vec![title, subtitle, bar])
    }

    fn window(&mut self, name: &str, idx: u32, x: f64, w: f64) -> Result<Shape> {
        let (y, _, h) = at::WINDOW;
        self.placeholder(name, (PhType::Obj, idx), (x, y, w, h), LevelStyle::default(), Anchor::Top, "")
    }

    pub(super) fn layout(&mut self, name: &str, kind: LayoutType, shapes: Vec<Shape>) -> Result<Layout> {
        Ok(Layout {
            id: LayoutId(self.id()?.0),
            name: name.into(),
            kind,
            shapes,
            background: None,
            show_master_shapes: true,
            preserve: true,
            color_map: None,
            raw_ext: None,
        })
    }
}

/// A subtitle's first level: bold light blue (accent 2), no bullet, at `size` pt.
fn subtitle_level(size: f64) -> LevelStyle {
    LevelStyle {
        para: ParaProps {
            align: Some(Align::Left),
            margin_left: Some(0.0),
            indent: Some(0.0),
            bullet: Some(Bullet::None),
            line_spacing: Some(Spacing::Pct(0.9)),
            space_before: Some(Spacing::Pts(0.0)),
            ..Default::default()
        },
        run: RunProps {
            size: Some(size),
            bold: Some(true),
            font: Some("+mj-lt".into()),
            fill: Some(Fill::solid(ColorRef::scheme(SchemeSlot::Accent2))),
            ..Default::default()
        },
    }
}

/// Gives `doc` (a new deck on the EECI theme, slide size `size`) the EECI master styles and layouts.
pub(super) fn apply(doc: &mut Presentation, size: Size) -> Result<()> {
    let (sx, sy) = (size.width / 960.0, size.height / 540.0);
    let mut b = Builder { doc, sx, sy };
    let n = 960.0;
    let (wy, ww, _) = at::WINDOW;
    let half = (ww - at::GAP) / 2.0;

    // Title slide: a short line, the title above the middle, the subtitle under it, a picture below.
    let title_slide = {
        let line = b.line("Line", at::LEFT, 34.0, 445.0, 0.75)?;
        let title_level = LevelStyle { run: RunProps { size: Some(35.0), ..Default::default() }, ..Default::default() };
        let title = b.placeholder("Title", (PhType::CtrTitle, 0), (at::LEFT, 84.6, 666.8, 77.4), title_level, Anchor::Bottom, "")?;
        let subtitle = b.placeholder(
            "Subtitle",
            (PhType::SubTitle, 1),
            (at::LEFT, 165.2, 666.8, 24.7),
            subtitle_level(22.0),
            Anchor::Top,
            "Click to add a subtitle",
        )?;
        let picture = b.placeholder("Picture", (PhType::Picture, 14), (0.0, 270.0, n, 270.0), LevelStyle::default(), Anchor::Middle, "")?;
        b.layout("Title Slide", LayoutType::Title, vec![line, title, subtitle, picture])?
    };
    let content = {
        let mut v = b.header()?;
        v.push(b.window("Main Window", 1, at::LEFT, ww)?);
        v.push(b.slide_number()?);
        b.layout("Title, Subtitle and Content", LayoutType::TitleAndContent, v)?
    };
    let two = {
        let mut v = b.header()?;
        v.push(b.window("Left Window", 1, at::LEFT, half)?);
        v.push(b.window("Right Window", 2, at::LEFT + half + at::GAP, half)?);
        v.push(b.slide_number()?);
        b.layout("Title, Subtitle and Two Contents", LayoutType::TwoContent, v)?
    };
    let header_only = {
        let mut v = b.header()?;
        v.push(b.slide_number()?);
        b.layout("Title and Subtitle Only", LayoutType::TitleOnly, v)?
    };
    let section = {
        let line = b.line("Line", at::LEFT, 200.0, 445.0, 0.75)?;
        let title_level = LevelStyle { run: RunProps { size: Some(35.0), ..Default::default() }, ..Default::default() };
        let title = b.placeholder("Title", (PhType::Title, 0), (at::LEFT, 212.0, 890.3, 77.4), title_level, Anchor::Top, "")?;
        let subtitle = b.placeholder(
            "Subtitle",
            (PhType::Body, 1),
            (at::LEFT, 294.0, 890.3, 24.7),
            subtitle_level(22.0),
            Anchor::Top,
            "Click to add a subtitle",
        )?;
        let number = b.slide_number()?;
        b.layout("Section Header", LayoutType::SectionHeader, vec![line, title, subtitle, number])?
    };
    let blank = {
        let number = b.slide_number()?;
        b.layout("Blank", LayoutType::Blank, vec![number])?
    };
    let layouts = vec![title_slide, content, two, header_only, section, blank];
    let window = b.xfrm(at::LEFT, wy, ww, at::WINDOW.2);
    let title_box = b.xfrm(at::LEFT, at::TITLE.0, at::TITLE.1, at::TITLE.2);

    let master = Arc::make_mut(b.doc.masters.first_mut().ok_or_else(|| bad("file.new", "the deck has no master"))?);
    // Titles: deep blue (accent 1), bold, left, in the heading font.
    master.title_style.set(
        0,
        LevelStyle {
            para: ParaProps { align: Some(Align::Left), line_spacing: Some(Spacing::Pct(0.9)), ..Default::default() },
            run: RunProps {
                size: Some(22.0),
                bold: Some(true),
                font: Some("+mj-lt".into()),
                fill: Some(Fill::solid(ColorRef::scheme(SchemeSlot::Accent1))),
                ..Default::default()
            },
        },
    );
    // Body text: 18 pt first level, then 16 and 14, in the body font.
    for (level, size) in [(0, 18.0), (1, 16.0), (2, 14.0), (3, 14.0), (4, 14.0)] {
        if let Some(style) = master.body_style.levels.get_mut(level).and_then(Option::as_mut) {
            style.run.size = Some(size);
        }
    }
    // The master's own title and body placeholders sit where the layouts put them.
    for s in &mut master.shapes {
        match s.ph_type() {
            Some(PhType::Title) => s.xfrm = Some(title_box),
            Some(PhType::Body) => s.xfrm = Some(window),
            _ => {}
        }
    }
    master.layouts = layouts;
    Ok(())
}
