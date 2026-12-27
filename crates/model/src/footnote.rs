//! Footnotes, as LaTeX sets them: a raised number where the footnote is, and its text at the foot
//! of the slide under a short rule. A slide's footnotes are numbered 1, 2… in reading order (its
//! shapes in order, groups opened, then paragraphs and runs). The foot is drawn from the markers:
//! it is not a shape of the slide, so it follows its footnotes as they are typed, moved or deleted.

use deckcraft_color::SchemeSlot;
use deckcraft_geom::Xfrm;

use crate::resolve::{self, Ctx};
use crate::style::{ColorRef, Fill, Line};
use crate::text::{Paragraph, Run, RunKind, RunProps, TextBody};
use crate::{Geom, PhType, Shape, ShapeId, Slide};

/// Size of a footnote's text, in points.
pub const SIZE: f64 = 10.0;

/// The footnotes of `slide` in reading order: (shape, paragraph, run, text).
pub fn of_slide(slide: &Slide) -> Vec<(ShapeId, usize, usize, String)> {
    let mut out = Vec::new();
    crate::walk(&slide.shapes, &mut |sh, _| {
        for (pi, p) in sh.text.iter().flat_map(|t| t.paragraphs.iter().enumerate()) {
            for (ri, r) in p.runs.iter().enumerate() {
                if let RunKind::Footnote { text } = &r.kind {
                    out.push((sh.id, pi, ri, text.clone()));
                }
            }
        }
    });
    out
}

/// The number of the footnote at run `run` of paragraph `para` of shape `shape`, in the slide of
/// `pres` that holds it.
pub fn number(pres: &crate::Presentation, shape: ShapeId, para: usize, run: usize) -> Option<usize> {
    pres.slides.iter().find_map(|slide| {
        let notes = of_slide(slide);
        if !notes.iter().any(|(s, ..)| *s == shape) {
            return None;
        }
        notes.iter().position(|(s, p, r, _)| *s == shape && *p == para && *r == run).map(|i| i + 1)
    })
}

/// Shape ids the foot uses: above any real one.
const FOOT_ID: u32 = u32::MAX - 2;

/// The foot of `slide` (a short rule and a box of its footnotes, at the bottom left, aligned with
/// its title), or nothing when it has no footnote. `ctx` is the slide's.
pub fn foot(ctx: &Ctx, slide: &Slide) -> Vec<Shape> {
    let notes = of_slide(slide);
    if notes.is_empty() {
        return Vec::new();
    }
    let size = ctx.pres.slide_size;
    // Aligned with the slide's title, else a twentieth in.
    let left = slide
        .shapes
        .iter()
        .find(|s| s.ph_type().is_some_and(PhType::is_title))
        .map(|s| resolve::xfrm(ctx, s).x)
        .filter(|x| x.is_finite() && *x >= 0.0)
        .unwrap_or(size.width * 0.05);
    let line_h = SIZE * 1.25;
    let h = line_h * notes.len() as f64 + 4.0;
    let w = (size.width * 0.62).max(1.0);
    let y = (size.height - 12.0 - h).max(0.0);
    let small = RunProps { size: Some(SIZE), ..Default::default() };
    let mark = RunProps { size: Some(SIZE * 0.75), baseline: Some(0.33), ..Default::default() };
    let paragraphs = notes
        .iter()
        .enumerate()
        .map(|(i, (.., text))| Paragraph {
            // The text is LaTeX, as typed in `\footnote{…}`: shown as plain text here.
            runs: vec![Run::with(format!("{}", i + 1), mark.clone()), Run::with(format!(" {}", crate::bib::plain(text)), small.clone())],
            end_props: small.clone(),
            ..Default::default()
        })
        .collect();
    let mut body = TextBody { paragraphs, ..Default::default() };
    body.body.inset_l = Some(0.0);
    body.body.inset_r = Some(0.0);
    body.body.inset_t = Some(2.0);
    body.body.inset_b = Some(0.0);
    let rule = Shape {
        id: ShapeId(FOOT_ID),
        name: "Footnote rule".into(),
        xfrm: Some(Xfrm::new(left, y, (size.width * 0.2).max(1.0), 0.0)),
        geom: Geom::preset("line"),
        line: Some(Line::solid(ColorRef::scheme(SchemeSlot::Tx1), 0.5)),
        ..Default::default()
    };
    let text = Shape {
        id: ShapeId(FOOT_ID + 1),
        name: "Footnotes".into(),
        xfrm: Some(Xfrm::new(left, y, w, h)),
        geom: Geom::preset("rect"),
        fill: Some(Fill::None),
        line: Some(Line::none()),
        text_box: true,
        text: Some(body),
        ..Default::default()
    };
    vec![rule, text]
}
