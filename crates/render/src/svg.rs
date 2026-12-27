//! SVG pictures: read through craft-svg's bounded parser and drawn with resvg at the size they are
//! shown, so they stay sharp at any zoom, in exports and in the show.

use std::sync::{Arc, OnceLock};

use craft_svg::tree::{self, Limits, draw, usvg};

/// The largest side an SVG is drawn at, in pixels.
const MAX_SIDE: u32 = 8192;

/// Memory drawing one SVG may use, target included.
const BUDGET: u64 = 768 << 20;

/// What one SVG picture may hold. usvg converts the tree by recursion (about 15 kB of stack a
/// level, once more inside each embedded SVG), and pictures are drawn on threads with small
/// stacks: 32 levels, one embedded level, stay near 1 MB. Drawings from plotting libraries and
/// editors nest far less.
fn limits() -> Limits {
    Limits { tree_depth: 32, embedded_depth: 1, ..Limits::default() }
}

/// Whether `bytes` are an SVG (or SVGZ) file.
pub fn is_svg(bytes: &[u8]) -> bool {
    craft_svg::sniff::is_svg(bytes) || craft_svg::sniff::is_svgz(bytes)
}

/// The fonts an SVG's text is set in: the bundled ones, and the system's where there are any.
fn fonts() -> Arc<usvg::fontdb::Database> {
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            for data in deckcraft_fonts::bundled() {
                db.load_font_data(data.to_vec());
            }
            #[cfg(not(target_arch = "wasm32"))]
            db.load_system_fonts();
            Arc::new(db)
        })
        .clone()
}

/// The parsed drawing, or `None` when it is not a readable SVG within the limits.
fn parse(bytes: &[u8]) -> Option<usvg::Tree> {
    let limits = limits();
    let options = usvg::Options { fontdb: fonts(), image_href_resolver: tree::image_resolver(limits), ..usvg::Options::default() };
    tree::parse(bytes, &limits, &options).map_err(|e| log::debug!("SVG picture not read: {e}")).ok()
}

/// The drawing's own size in CSS pixels (96 per inch, so 0.75 pt each).
pub fn natural_size(bytes: &[u8]) -> Option<(f64, f64)> {
    let size = parse(bytes)?.size();
    let (w, h) = (f64::from(size.width()), f64::from(size.height()));
    (w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite()).then_some((w, h))
}

/// The drawing as straight RGBA with its longer side `side` px (at most [`MAX_SIDE`]), or `None`
/// when it cannot be read or would need more memory than allowed.
pub fn rasterize(bytes: &[u8], side: u32) -> Option<image::RgbaImage> {
    let tree = parse(bytes)?;
    let size = tree.size();
    let (w, h) = (f64::from(size.width()), f64::from(size.height()));
    if !(w > 0.0 && h > 0.0) {
        return None;
    }
    let k = f64::from(side.clamp(1, MAX_SIDE)) / w.max(h);
    let (pw, ph) = (((w * k).round() as u32).max(1), ((h * k).round() as u32).max(1));
    let ts = usvg::Transform::from_scale(k as f32, k as f32);
    let pixmap = draw::render(&tree, ts, pw, ph, 0, BUDGET).map_err(|e| log::debug!("SVG picture not drawn: {}", e.message)).ok()?;
    // tiny-skia's pixels are premultiplied; pictures are decoded to straight RGBA.
    let data = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    image::RgbaImage::from_raw(pw, ph, data)
}

#[cfg(test)]
mod tests {
    const SVG: &[u8] =
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><rect x="10" y="10" width="180" height="80" fill="#c00"/></svg>"##;

    #[test]
    fn an_svg_is_drawn_at_the_size_asked_with_its_proportions() {
        assert!(super::is_svg(SVG) && !super::is_svg(b"\x89PNG\r\n\x1a\n"));
        let (w, h) = super::natural_size(SVG).unwrap();
        assert!((w / h - 2.0).abs() < 1e-6, "its own size keeps its proportions");
        let small = super::rasterize(SVG, 64).unwrap();
        let large = super::rasterize(SVG, 1024).unwrap();
        assert!(large.width() > small.width() * 8, "drawn larger, not scaled up from a small copy");
        assert_eq!(large.width(), large.height() * 2);
        // Its rectangle is painted, the margin around it left clear.
        let (cx, cy) = (large.width() / 2, large.height() / 2);
        assert!(large.get_pixel(cx, cy)[0] > 150 && large.get_pixel(cx, cy)[3] == 255);
        assert_eq!(large.get_pixel(1, 1)[3], 0);
    }
}
