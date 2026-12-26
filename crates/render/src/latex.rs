//! LaTeX boxes: the box's text as TeX typeset it (deckcraft-tex), drawn as vector paths at the
//! top-left of the box's text area. The first line's baseline sits `height` below the area's top
//! whatever the rest of the box does, so editing never moves the lines above the edit.

use deckcraft_model::Shape;
use deckcraft_tex::{Lookup, TexPaint};
use kurbo::{Affine, Rect};
use vello_cpu::RenderContext;
use vello_cpu::peniko;

/// What drawing a LaTeX box did.
pub(crate) enum Drawn {
    /// Drawn from TeX's result; its bounds in shape space.
    Typeset(Rect),
    /// Nothing from TeX yet (or no result ever): the caller shows the source instead.
    Source { failed: bool },
}

/// Draw the LaTeX box `s` in shape space `m`. `deck` is asked to typeset first (a no-op when
/// nothing changed since the last request).
pub(crate) fn draw(ctx: &mut RenderContext, deck: &deckcraft_model::Presentation, s: &Shape, m: Affine) -> Drawn {
    deckcraft_tex::request(deck);
    let Some((l, t, _)) = deckcraft_tex::text_area(s) else { return Drawn::Source { failed: false } };
    let Some(found) = deckcraft_tex::lookup_shape(s) else { return Drawn::Source { failed: false } };
    let failed = matches!(found, Lookup::Failed(..));
    let Some(tex) = found.tex() else { return Drawn::Source { failed } };
    let at = m * Affine::translate((l, t));
    ctx.set_transform(at);
    for item in &tex.items {
        if let Some(clip) = &item.clip {
            ctx.push_clip_layer(clip);
        }
        match &item.paint {
            TexPaint::Fill { rgba, even_odd } => {
                ctx.set_paint(peniko::Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]));
                ctx.set_fill_rule(if *even_odd { peniko::Fill::EvenOdd } else { peniko::Fill::NonZero });
                ctx.fill_path(&item.path);
            }
            TexPaint::Stroke { rgba, width, cap, join, miter_limit, dashes, dash_offset } => {
                ctx.set_paint(peniko::Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]));
                let mut stroke = kurbo::Stroke::new(*width)
                    .with_caps(match cap {
                        deckcraft_tex::vector::Cap::Butt => kurbo::Cap::Butt,
                        deckcraft_tex::vector::Cap::Round => kurbo::Cap::Round,
                        deckcraft_tex::vector::Cap::Square => kurbo::Cap::Square,
                    })
                    .with_join(match join {
                        deckcraft_tex::vector::Join::Miter => kurbo::Join::Miter,
                        deckcraft_tex::vector::Join::Round => kurbo::Join::Round,
                        deckcraft_tex::vector::Join::Bevel => kurbo::Join::Bevel,
                    })
                    .with_miter_limit(*miter_limit);
                if !dashes.is_empty() {
                    stroke = stroke.with_dashes(*dash_offset, dashes.iter().copied());
                }
                ctx.set_stroke(stroke);
                ctx.stroke_path(&item.path);
            }
        }
        if item.clip.is_some() {
            ctx.pop_layer();
        }
    }
    ctx.set_fill_rule(peniko::Fill::NonZero);
    Drawn::Typeset(Rect::new(l, t, l + tex.width, t + tex.height + tex.depth))
}
