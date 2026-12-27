//! LaTeX boxes: the box's text as TeX typeset it (deckcraft-tex), drawn as vector paths at the
//! top-left of the box's text area. The first line's baseline sits `height` below the area's top
//! whatever the rest of the box does, so editing never moves the lines above the edit.

use deckcraft_model::Shape;
use deckcraft_tex::{Lookup, TexPaint};
use kurbo::{Affine, Rect, Shape as _};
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
    draw_tex(ctx, tex, m * Affine::translate((l, t)), None, 1.0);
    Drawn::Typeset(Rect::new(l, t, l + tex.width, t + tex.height + tex.depth))
}

/// Draw TeX's paths at `at` (the box's top-left corner). `ink` replaces TeX's black (an equation
/// takes its text's colour); `opacity` multiplies every colour's alpha.
pub(crate) fn draw_tex(ctx: &mut RenderContext, tex: &deckcraft_tex::TexBox, at: Affine, ink: Option<[u8; 4]>, opacity: f64) {
    ctx.set_transform(at);
    let paint = |rgba: &[u8; 4]| {
        let c = match ink {
            Some(ink) if rgba[0] == 0 && rgba[1] == 0 && rgba[2] == 0 => {
                [ink[0], ink[1], ink[2], ((f64::from(ink[3]) * f64::from(rgba[3])) / 255.0) as u8]
            }
            _ => *rgba,
        };
        peniko::Color::from_rgba8(c[0], c[1], c[2], (f64::from(c[3]) * opacity.clamp(0.0, 1.0)).round() as u8)
    };
    for item in &tex.items {
        if let Some(clip) = &item.clip {
            ctx.push_clip_layer(clip);
        }
        match &item.paint {
            TexPaint::Fill { rgba, even_odd } => {
                ctx.set_paint(paint(rgba));
                ctx.set_fill_rule(if *even_odd { peniko::Fill::EvenOdd } else { peniko::Fill::NonZero });
                ctx.fill_path(&item.path);
            }
            TexPaint::Stroke { rgba, width, cap, join, miter_limit, dashes, dash_offset } => {
                ctx.set_paint(paint(rgba));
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
}

/// Draw the equations of a laid-out text in text space `m`; `visible` gives a paragraph's offset
/// and opacity under animation, or `None` when it is hidden.
pub(crate) fn draw_equations(
    ctx: &mut RenderContext,
    l: &deckcraft_text::TextLayout,
    m: Affine,
    visible: impl Fn(usize) -> Option<(kurbo::Vec2, f64)>,
) {
    for eq in &l.equations {
        let Some((offset, opacity)) = visible(eq.para) else { continue };
        let m = m * Affine::translate(offset);
        let top = eq.baseline - eq.height;
        match &eq.tex {
            Some(tex) => {
                let ink = [eq.color.r, eq.color.g, eq.color.b, eq.color.a];
                draw_tex(ctx, tex, m * Affine::translate((eq.x, top)) * Affine::scale(eq.scale), Some(ink), opacity);
            }
            None => {
                // Not typeset yet (grey) or not typesettable (red): a box of about its size.
                ctx.set_transform(m);
                let r = Rect::new(eq.x, top, eq.x + eq.width, eq.baseline + eq.depth);
                let (fill, line) =
                    if eq.failed { ((0xC0, 0x1C, 0x1C, 40), (0xC0, 0x1C, 0x1C, 255)) } else { ((0x80, 0x80, 0x80, 30), (0x80, 0x80, 0x80, 160)) };
                ctx.set_paint(peniko::Color::from_rgba8(fill.0, fill.1, fill.2, (f64::from(fill.3) * opacity) as u8));
                ctx.fill_rect(&r);
                ctx.set_paint(peniko::Color::from_rgba8(line.0, line.1, line.2, (f64::from(line.3) * opacity) as u8));
                ctx.set_stroke(kurbo::Stroke::new((eq.height + eq.depth) * 0.04).with_dashes(0.0, [r.height() * 0.15, r.height() * 0.1]));
                ctx.stroke_path(&r.to_path(0.1));
            }
        }
    }
}

/// TeX's box alone on a transparent canvas, `scale` pixels per point with `pad` points around it,
/// its black drawn in `ink` (gallery previews of equations). `None` for an empty box.
pub fn render_tex(tex: &deckcraft_tex::TexBox, scale: f64, pad: f64, ink: [u8; 4]) -> Option<crate::Image> {
    let w = ((tex.width + 2.0 * pad) * scale).ceil();
    let h = ((tex.height + tex.depth + 2.0 * pad) * scale).ceil();
    if !(w.is_finite() && h.is_finite() && w >= 1.0 && h >= 1.0) || w > 4096.0 || h > 4096.0 {
        return None;
    }
    let (w, h) = (w as u16, h as u16);
    let mut ctx = RenderContext::new_with(w, h, vello_cpu::RenderSettings { num_threads: 0, ..Default::default() });
    draw_tex(&mut ctx, tex, Affine::scale(scale) * Affine::translate((pad, pad)), Some(ink), 1.0);
    crate::renderer::RENDERER.with(|r| Some(r.borrow_mut().finish(ctx, w, h)))
}
