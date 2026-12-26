//! A typeset box as vector paths: retex's SVG of the box's page (glyphs as outlines) read with
//! usvg and flattened into filled and stroked paths in the box's own space.

use std::sync::Arc;

use kurbo::{Affine, BezPath, Point};

/// How a path is painted. Colours are straight (not premultiplied) RGBA.
#[derive(Clone, Debug, PartialEq)]
pub enum TexPaint {
    Fill { rgba: [u8; 4], even_odd: bool },
    Stroke { rgba: [u8; 4], width: f64, cap: Cap, join: Join, miter_limit: f64, dashes: Vec<f64>, dash_offset: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Miter,
    Round,
    Bevel,
}

/// One painted path, in the box's space: PostScript points from the box's top-left corner, y down.
#[derive(Clone, Debug)]
pub struct TexItem {
    pub path: BezPath,
    pub paint: TexPaint,
    /// The clip of the innermost clipped group around the path, in the same space.
    pub clip: Option<Arc<BezPath>>,
}

/// A typeset box: its paths and TeX's metrics, in PostScript points. The baseline of its first
/// line is `height` below its top; its page is `height + depth` tall.
#[derive(Clone, Debug, Default)]
pub struct TexBox {
    pub items: Vec<TexItem>,
    pub width: f64,
    pub height: f64,
    pub depth: f64,
    /// Things on the page that are not drawn yet (pictures, gradients, patterns, masks).
    pub unsupported: usize,
}

/// Read retex's SVG of a box's page. `None` when usvg cannot parse it.
pub fn from_svg(svg: &str, width: f64, height: f64, depth: f64) -> Option<TexBox> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let mut out = TexBox { items: Vec::new(), width, height, depth, unsupported: 0 };
    // retex's SVG is in PostScript points; scale anyway in case its size and TeX's box differ in
    // rounding, so the drawing fills the box TeX measured.
    let size = tree.size();
    let sx = if size.width() > 0.0 && width > 0.0 { width / f64::from(size.width()) } else { 1.0 };
    let sy = if size.height() > 0.0 && height + depth > 0.0 { (height + depth) / f64::from(size.height()) } else { 1.0 };
    let fit = Affine::scale_non_uniform(sx, sy);
    walk(tree.root(), fit, None, &mut out);
    Some(out)
}

fn affine(t: usvg::Transform) -> Affine {
    Affine::new([f64::from(t.sx), f64::from(t.ky), f64::from(t.kx), f64::from(t.sy), f64::from(t.tx), f64::from(t.ty)])
}

fn bez(path: &usvg::tiny_skia_path::Path, m: Affine) -> BezPath {
    use usvg::tiny_skia_path::PathSegment;
    let p = |q: usvg::tiny_skia_path::Point| m * Point::new(f64::from(q.x), f64::from(q.y));
    let mut b = BezPath::new();
    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(a) => b.move_to(p(a)),
            PathSegment::LineTo(a) => b.line_to(p(a)),
            PathSegment::QuadTo(a, c) => b.quad_to(p(a), p(c)),
            PathSegment::CubicTo(a, c, d) => b.curve_to(p(a), p(c), p(d)),
            PathSegment::Close => b.close_path(),
        }
    }
    b
}

fn rgba(paint: &usvg::Paint, opacity: f32) -> Option<[u8; 4]> {
    match paint {
        usvg::Paint::Color(c) => Some([c.red, c.green, c.blue, (opacity.clamp(0.0, 1.0) * 255.0).round() as u8]),
        _ => None,
    }
}

/// A clip path in the box's space. As resvg reads it: in the space of the group that uses it
/// (`base`, that group's absolute transform), then the clip's own transform, then the relative
/// transforms of the groups inside it.
fn clip_path(clip: &usvg::ClipPath, base: Affine) -> BezPath {
    fn rec(g: &usvg::Group, m: Affine, b: &mut BezPath) {
        for n in g.children() {
            match n {
                usvg::Node::Path(p) => b.extend(bez(p.data(), m).elements().iter().copied()),
                usvg::Node::Group(g) => rec(g, m * affine(g.transform()), b),
                _ => {}
            }
        }
    }
    let mut b = BezPath::new();
    rec(clip.root(), base * affine(clip.transform()), &mut b);
    b
}

fn walk(g: &usvg::Group, fit: Affine, clip: Option<Arc<BezPath>>, out: &mut TexBox) {
    let clip = match g.clip_path() {
        Some(c) => Some(Arc::new(clip_path(c, fit * affine(g.abs_transform())))),
        None => clip,
    };
    if g.mask().is_some() {
        out.unsupported += 1;
    }
    let group_opacity = g.opacity().get();
    for n in g.children() {
        match n {
            usvg::Node::Group(child) => walk(child, fit, clip.clone(), out),
            usvg::Node::Path(p) => {
                if !p.is_visible() {
                    continue;
                }
                let path = bez(p.data(), fit * affine(p.abs_transform()));
                if let Some(f) = p.fill() {
                    match rgba(f.paint(), f.opacity().get() * group_opacity) {
                        Some(rgba) => out.items.push(TexItem {
                            path: path.clone(),
                            paint: TexPaint::Fill { rgba, even_odd: f.rule() == usvg::FillRule::EvenOdd },
                            clip: clip.clone(),
                        }),
                        None => out.unsupported += 1,
                    }
                }
                if let Some(s) = p.stroke() {
                    let Some(rgba) = rgba(s.paint(), s.opacity().get() * group_opacity) else {
                        out.unsupported += 1;
                        continue;
                    };
                    // Stroke widths scale with the path's transform; TeX output keeps it uniform.
                    let m = fit * affine(p.abs_transform());
                    let k = m.determinant().abs().sqrt();
                    out.items.push(TexItem {
                        path,
                        paint: TexPaint::Stroke {
                            rgba,
                            width: f64::from(s.width().get()) * k,
                            cap: match s.linecap() {
                                usvg::LineCap::Butt => Cap::Butt,
                                usvg::LineCap::Round => Cap::Round,
                                usvg::LineCap::Square => Cap::Square,
                            },
                            join: match s.linejoin() {
                                usvg::LineJoin::Round => Join::Round,
                                usvg::LineJoin::Bevel => Join::Bevel,
                                _ => Join::Miter,
                            },
                            miter_limit: f64::from(s.miterlimit().get()),
                            dashes: s.dasharray().map(|d| d.iter().map(|x| f64::from(*x) * k).collect()).unwrap_or_default(),
                            dash_offset: f64::from(s.dashoffset()) * k,
                        },
                        clip: clip.clone(),
                    });
                }
            }
            usvg::Node::Image(_) | usvg::Node::Text(_) => out.unsupported += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Shape;

    #[test]
    fn paths_land_in_the_box_with_their_colours() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20pt" height="10pt" viewBox="0 0 20 10">
            <g transform="translate(5 2)"><path d="M0 0 H10 V5 H0 Z" fill="rgb(255,0,0)"/></g>
            <path d="M0 9 H20" fill="none" stroke="blue" stroke-width="0.5"/></svg>"#;
        let b = from_svg(svg, 20.0, 7.0, 3.0);
        let Some(b) = b else { panic!("parse") };
        assert_eq!(b.items.len(), 2);
        let r = b.items[0].path.bounding_box();
        assert!(r.x0 > 4.0 && r.x1 < 16.0 && r.y0 > 1.0 && r.y1 < 8.0, "{r:?}");
        assert!(matches!(b.items[0].paint, TexPaint::Fill { rgba: [255, 0, 0, 255], .. }));
        assert!(matches!(b.items[1].paint, TexPaint::Stroke { .. }));
    }

    #[test]
    fn a_page_clip_does_not_cut_the_page() {
        // As retex writes a page: sizes in pt (usvg scales them to px), a page-sized clip on an
        // untransformed group, and the glyphs under a flipped group inside it.
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100pt" height="10pt" viewBox="0 0 100 10">
            <defs><clipPath id="c"><rect x="0" y="0" width="100" height="10"/></clipPath></defs>
            <g clip-path="url(#c)"><g transform="matrix(1 0 0 -1 0 10)"><path d="M1 1 H99 V9 H1 Z"/></g></g></svg>"#;
        let Some(b) = from_svg(svg, 100.0, 8.0, 2.0) else { panic!("parse") };
        let Some(clip) = b.items[0].clip.as_ref() else { panic!("no clip") };
        let (c, p) = (clip.bounding_box(), b.items[0].path.bounding_box());
        assert!(c.contains_rect(p), "clip {c:?} cuts path {p:?}");
    }
}
