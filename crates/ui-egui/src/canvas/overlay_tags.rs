//! Overlay tags: beside each shape and run of paragraphs that does not show on every step of the
//! slide, the steps it shows on (`2–` for beamer's `<2->`), as the editor's only sign of pauses
//! and overlay specifications. Not part of the slide: the show and exports never draw them.

use std::sync::Arc;

use craft::behavior::Proposal;
use craft::behavior::kurbo::Point;
use craft::ui::canvas::CanvasSpace;
use craft::ui::contract::Show as _;
use craft::ui::display::Badge;
use deckcraft_engine::Target;
use deckcraft_model::overlay::{self, Range};
use deckcraft_model::resolve::{self, Ctx};
use egui::{Rect, Ui, pos2};

use crate::SlideApp;

/// `2–`, `1–3`, `3`, `1,3–` (an en dash: interface fonts draw `->` as an arrow).
fn label(ranges: &[Range]) -> String {
    let parts: Vec<String> = ranges
        .iter()
        .map(|r| match r.to {
            None => format!("{}\u{2013}", r.from),
            Some(to) if to == r.from => r.from.to_string(),
            Some(to) => format!("{}\u{2013}{to}", r.from),
        })
        .collect();
    parts.join(",")
}

/// A tag: its text and the slide point its right edge sits at, vertically centred.
type Tags = Vec<(String, Point)>;

/// The tags of slide `i`, laid out once per version of the slide.
fn tags(ui: &Ui, doc: &deckcraft_model::Presentation, i: usize) -> Arc<Tags> {
    let Some(slide) = doc.slides.get(i) else { return Arc::default() };
    let key = egui::Id::unique(("deckcraft.overlayTags", Arc::as_ptr(slide) as usize, i));
    if let Some(found) = ui.ctx().data(|d| d.get_temp::<Arc<Tags>>(key)) {
        return found;
    }
    let mut out = Tags::new();
    if overlay::has_overlays(slide) {
        let plan = overlay::plan(slide);
        let placed = deckcraft_render::place_slide_with(doc, i, &deckcraft_render::RenderOpts::default());
        let rctx = Ctx::for_slide(doc, slide);
        let mut last: Option<(deckcraft_model::ShapeId, Vec<Range>)> = None;
        // Alerts are tagged `!2` beside the steps tag of the same place.
        let alerts = plan.alerts.iter().map(|a| (a, true));
        for (item, alert) in plan.items.iter().map(|i| (i, false)).chain(alerts) {
            let only = !alert && item.paragraph.is_some_and(|p| plan.collapsing.contains(&(item.shape, p)));
            let text_of = |ranges: &[Range]| match (alert, only) {
                (true, _) => format!("!{}", label(ranges)),
                (false, true) => format!("{} only", label(ranges)),
                (false, false) => label(ranges),
            };
            let Some(shape) = slide.shape(item.shape) else { continue };
            match item.paragraph {
                None => {
                    if let Some(rctx) = &rctx {
                        let x = resolve::xfrm(rctx, shape);
                        out.push((text_of(&item.ranges), Point::new(x.x, x.y + if alert { 24.0 } else { 8.0 })));
                    }
                    last = None;
                }
                Some(p) => {
                    // A run of paragraphs on the same steps carries one tag, at its first.
                    if !alert && last.as_ref().is_some_and(|(id, r)| *id == item.shape && *r == item.ranges) {
                        continue;
                    }
                    last = Some((item.shape, item.ranges.clone()));
                    let Some(text) = placed.texts.iter().find(|t| t.shape == item.shape) else { continue };
                    let Some(line) = text.layout.lines.iter().find(|l| l.para == p) else { continue };
                    let at = text.transform * Point::new(0.0, (line.top + line.bottom) / 2.0);
                    // An alert tag stands left of a steps tag on the same line.
                    let shift = if alert && plan.items.iter().any(|i| i.shape == item.shape && i.paragraph == item.paragraph) { -48.0 } else { 0.0 };
                    out.push((text_of(&item.ranges), Point::new(at.x + shift, at.y)));
                }
            }
        }
    }
    let out = Arc::new(out);
    ui.ctx().data_mut(|d| d.insert_temp(key, out.clone()));
    out
}

/// Draws the current slide's overlay tags in the left margin of what they mark.
pub(crate) fn show(app: &SlideApp, ui: &mut Ui, space: &CanvasSpace) {
    let Some(d) = app.session.active() else { return };
    if d.selection.target != Target::Slides {
        return;
    }
    let tags = tags(ui, &d.doc, d.selection.slide);
    for (text, at) in tags.iter() {
        let anchor = space.view.to_screen(*at);
        let mut badge = Badge::new(text.clone());
        let size = badge.measure_in(ui, Proposal::Width(160.0));
        let rect = Rect::from_min_size(pos2(anchor.x - size.x - 6.0, anchor.y - size.y / 2.0), size);
        if space.view.rect.intersects(rect) {
            badge.show_at(ui, rect);
        }
    }
}
