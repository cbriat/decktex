//! PDF pictures (figures from LaTeX talks: plots, diagrams; the pages of a PDF opened as slides):
//! the first page or the one the picture names, drawn by craft-pdf's renderer at the size it is
//! shown, so it stays sharp at any zoom, in exports and in the show.

use craft_pdf::raster::{self, Options, RenderCache};

/// The largest side a PDF picture is drawn at, in pixels.
const MAX_SIDE: u32 = 8192;

/// Whether `bytes` are a PDF file (its header within the first kilobyte, as readers allow).
pub fn is_pdf(bytes: &[u8]) -> bool {
    bytes.get(..bytes.len().min(1024)).is_some_and(|head| head.windows(5).any(|w| w == b"%PDF-"))
}

/// Page `index` (the last when there are fewer), as it is shown (rotation and crop box
/// applied), in points.
fn page_size(bytes: &[u8], index: usize) -> Option<(f64, f64)> {
    let pdf = craft_pdf::open_slice(bytes, None).ok()?;
    let pages = pdf.pages();
    let page = pages.get(index.min(pages.len().saturating_sub(1)))?;
    let (w, h) = page.render_dimensions();
    let (w, h) = (f64::from(w), f64::from(h));
    (w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0).then_some((w, h))
}

/// The first page's size in CSS pixels (96 per inch, so 0.75 pt each).
pub fn natural_size(bytes: &[u8]) -> Option<(f64, f64)> {
    page_natural_size(bytes, 0)
}

/// Page `index`'s size in CSS pixels, as [`natural_size`].
pub fn page_natural_size(bytes: &[u8], index: usize) -> Option<(f64, f64)> {
    page_size(bytes, index).map(|(w, h)| (w / 0.75, h / 0.75))
}

/// Each page's size as shown, in points; `None` when the file cannot be read.
pub fn page_sizes(bytes: &[u8]) -> Option<Vec<(f64, f64)>> {
    let pdf = craft_pdf::open_slice(bytes, None).map_err(|e| log::debug!("PDF not read: {e:?}")).ok()?;
    let sizes = pdf
        .pages()
        .iter()
        .map(|p| {
            let (w, h) = p.render_dimensions();
            (f64::from(w), f64::from(h))
        })
        .collect();
    Some(sizes)
}

/// The first page as straight RGBA with its longer side `side` px (at most [`MAX_SIDE`]),
/// transparent where it draws nothing; `None` when it cannot be read or drawn.
pub fn rasterize(bytes: &[u8], side: u32) -> Option<image::RgbaImage> {
    rasterize_page(bytes, side, 0)
}

/// Page `index` (the last when there are fewer) as [`rasterize`] draws the first.
pub fn rasterize_page(bytes: &[u8], side: u32, index: usize) -> Option<image::RgbaImage> {
    let pdf = craft_pdf::open_slice(bytes, None).map_err(|e| log::debug!("PDF picture not read: {e:?}")).ok()?;
    let pages = pdf.pages();
    let page = pages.get(index.min(pages.len().saturating_sub(1)))?;
    let (w, h) = page.render_dimensions();
    let longer = w.max(h);
    if !longer.is_finite() || longer <= 0.0 {
        return None;
    }
    let k = side.clamp(16, MAX_SIDE) as f32 / longer;
    let options = Options { scale: [k, k], ..Options::default() };
    let cache = RenderCache::new();
    let out = raster::render(page, &cache, &Default::default(), &options).map_err(|e| log::debug!("PDF picture not drawn: {e:?}")).ok()?;
    let (rw, rh) = (out.width, out.height);
    let mut px = out.bytes().to_vec();
    // Premultiplied to straight.
    for p in px.as_chunks_mut::<4>().0 {
        let a = u32::from(p[3]);
        if a != 0 && a != 255 {
            for c in p.iter_mut().take(3) {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    image::RgbaImage::from_raw(rw, rh, px)
}
