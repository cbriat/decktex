//! A PDF opened as a deck: a slide per page, the page itself as a picture that fills the slide.
//! Any PDF opens this way, from any tool (a beamer talk, an exported Keynote or Google Slides
//! deck), on any system. The file is kept once, whole, and each slide's picture shows its page
//! (`PictureFill::page`), so the pages stay vector; their text and drawings cannot be edited.

use deckcraft_geom::{Size, Xfrm};
use deckcraft_model::style::PictureFill;
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

use crate::EngineError;

type Result<T> = std::result::Result<T, EngineError>;

/// Whether `name` and `bytes` are a PDF file.
pub fn is_pdf(name: &str, bytes: &[u8]) -> bool {
    name.to_ascii_lowercase().ends_with(".pdf") || deckcraft_render::pdfpic::is_pdf(bytes)
}

/// The deck of the PDF `bytes` (named `name`): slides as large as its first page, each page a
/// picture on a blank slide, fitted and centred where its size differs. Its notes say what the
/// slides are.
pub fn import(name: &str, bytes: &[u8]) -> Result<(Presentation, Vec<String>)> {
    let sizes = deckcraft_render::pdfpic::page_sizes(bytes).ok_or_else(|| EngineError::Other(format!("{name}: not a PDF DeckTeX can read")))?;
    let usable = |&(w, h): &(f64, f64)| w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0;
    let &(w, h) = sizes.iter().find(|s| usable(s)).ok_or_else(|| EngineError::Other(format!("{name}: the PDF has no pages DeckTeX can read")))?;
    let mut p = defaults::blank_presentation(Size::new(w, h), Default::default(), false);
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank)
        .or_else(|| p.masters.first().and_then(|m| m.layouts.first()).map(|l| l.id))
        .ok_or_else(|| EngineError::Other(format!("{name}: no slide layout to put its pages on")))?;
    let file = std::path::Path::new(name).file_name().and_then(|s| s.to_str()).unwrap_or("talk.pdf").to_owned();
    let stem = std::path::Path::new(&file).file_stem().and_then(|s| s.to_str()).unwrap_or("PDF").to_owned();
    let full = || EngineError::Other(format!("{name}: too many pages for one deck"));
    // The whole file once; every slide shows one of its pages.
    let media = p.add_media(&file, "application/pdf", bytes.to_vec()).ok_or_else(full)?;
    let mut count = 0;
    for (i, &(pw, ph)) in sizes.iter().enumerate() {
        if !usable(&(pw, ph)) {
            continue;
        }
        let label = format!("Page {}", i + 1);
        let mut slide = defaults::new_slide(&mut p, layout).ok_or_else(full)?;
        // The page at the largest size that fits the slide, centred.
        let k = (w / pw).min(h / ph);
        let (sw, sh) = (pw * k, ph * k);
        let page = u32::try_from(i).map_err(|_| full())?;
        slide.shapes.push(Shape {
            id: ShapeId(p.alloc_id().ok_or_else(full)?),
            name: label.clone(),
            descr: format!("{label} of {stem}"),
            xfrm: Some(Xfrm::new((w - sw) / 2.0, (h - sh) / 2.0, sw, sh)),
            kind: ShapeKind::Picture { fill: PictureFill { media, page: Some(page), ..Default::default() } },
            ..Default::default()
        });
        p.slides.push(std::sync::Arc::new(slide));
        count += 1;
    }
    let notes = vec![format!(
        "{name} opened as {count} slides: each page is a picture of the page, so its text cannot be edited. Save it as a new presentation."
    )];
    Ok((p, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pdf_opens_as_a_slide_per_page_each_filled_by_its_page() {
        // A deck exported as PDF and opened again: a slide per page, as large as the page.
        let mut s = crate::Session::with_new();
        s.execute("slide.new", &serde_json::json!({"layout": "titleAndContent", "title": "Second"})).unwrap();
        let deck = &s.doc().unwrap().doc;
        let pdf = deckcraft_pdf::export(deck, &Default::default()).unwrap();
        let (p, notes) = crate::cmd::file::open_checked("talk.pdf", &pdf).map(|(p, d)| (p, d.notes)).unwrap();
        assert_eq!(p.slides.len(), deck.slides.len());
        assert!((p.slide_size.width - deck.slide_size.width).abs() < 0.5 && (p.slide_size.height - deck.slide_size.height).abs() < 0.5);
        for slide in &p.slides {
            let pictures: Vec<&Shape> = slide.shapes.iter().filter(|sh| matches!(sh.kind, ShapeKind::Picture { .. })).collect();
            assert_eq!(pictures.len(), 1);
            let x = pictures[0].xfrm.unwrap();
            assert!((x.w - p.slide_size.width).abs() < 0.5 && (x.h - p.slide_size.height).abs() < 0.5, "the page fills the slide");
        }
        // The app says what the slides are.
        assert!(notes.iter().any(|n| n.contains("cannot be edited")), "{notes:?}");
        // The file is kept once; each slide shows its own page, in order.
        assert_eq!(p.media.len(), 1);
        let pages: Vec<Option<u32>> = p
            .slides
            .iter()
            .flat_map(|s| &s.shapes)
            .filter_map(|sh| if let ShapeKind::Picture { fill } = &sh.kind { Some(fill.page) } else { None })
            .collect();
        assert_eq!(pages, (0..p.slides.len() as u32).map(Some).collect::<Vec<_>>());
        // The LaTeX export writes the file once and each slide its page.
        let tex = crate::cmd::texexport::beamer(&p, "deck");
        assert_eq!(tex.files.iter().filter(|(n, _)| n.ends_with(".pdf")).count(), 1);
        assert!(tex.tex.contains(",page=1]") && tex.tex.contains(",page=2]"), "{}", tex.tex);
        // A PowerPoint copy has no PDF pictures: a PNG for each page, different pages different.
        let pptx = crate::cmd::file::save_bytes(&p, "pptx").unwrap();
        let back = deckcraft_pptx::import(&pptx).unwrap();
        let shown: Vec<deckcraft_model::MediaId> = back
            .slides
            .iter()
            .flat_map(|s| &s.shapes)
            .filter_map(|sh| if let ShapeKind::Picture { fill } = &sh.kind { Some(fill.media) } else { None })
            .collect();
        assert_eq!(shown.len(), p.slides.len());
        assert!(shown.iter().all(|m| back.media(*m).is_some_and(|i| i.content_type == "image/png")));
        assert_ne!(back.media(shown[0]).map(|i| i.data.clone()), back.media(shown[1]).map(|i| i.data.clone()), "each slide its own page");
    }
}
