//! Pictures written as SVG alone (Keynote): no image of the blip's own, the SVG in its
//! `asvg:svgBlip` extension. They open with the SVG as their image, not as empty shapes.

use std::io::{Cursor, Read, Write};

use deckcraft_model::style::PictureFill;
use deckcraft_model::{Shape, ShapeKind, defaults};

/// A 1×1 PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
    0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0,
    0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="red"/></svg>"#;

#[test]
fn a_picture_keynote_wrote_as_svg_alone_opens_as_that_svg() {
    let mut p = defaults::new_presentation(None);
    let media = p.add_media("figure.png", "image/png", PNG.to_vec()).expect("media");
    let picture = Shape {
        name: "Graphic 11".into(),
        xfrm: Some(deckcraft_geom::Xfrm::new(100.0, 100.0, 200.0, 150.0)),
        kind: ShapeKind::Picture { fill: PictureFill { media, ..Default::default() } },
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes.push(picture);
    let bytes = deckcraft_pptx::export(&p).expect("export");

    // The picture as Keynote writes it: its blip without an image, the SVG in the extension, and
    // the image part holding the SVG.
    let mut z = zip::ZipArchive::new(Cursor::new(&bytes)).expect("zip");
    let mut slide = String::new();
    z.by_name("ppt/slides/slide1.xml").expect("slide").read_to_string(&mut slide).expect("read");
    let start = slide.find("<a:blip ").expect("the picture's blip");
    let rid_at = start + slide[start..].find("r:embed=\"").expect("its image") + "r:embed=\"".len();
    let rid = slide[rid_at..].split('"').next().expect("rid").to_owned();
    let open_end = start + slide[start..].find('>').expect("blip tag end");
    let end = if slide[..=open_end].ends_with("/>") {
        open_end + 1
    } else {
        open_end + slide[open_end..].find("</a:blip>").expect("blip end") + "</a:blip>".len()
    };
    let svg_blip = format!(
        r#"<a:blip><a:extLst><a:ext uri="{{96DAC541-7B7A-43D3-8B79-37D633B846F1}}"><asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="{rid}"/></a:ext></a:extLst></a:blip>"#
    );
    let slide = format!("{}{svg_blip}{}", &slide[..start], &slide[end..]);
    let mut rels = String::new();
    z.by_name("ppt/slides/_rels/slide1.xml.rels").expect("rels").read_to_string(&mut rels).expect("read");
    let at = rels.find(&format!("Id=\"{rid}\"")).expect("the image's relationship");
    let rel = &rels[rels[..at].rfind('<').expect("rel start")..];
    let target = rel.split("Target=\"").nth(1).and_then(|t| t.split('"').next()).expect("target");
    let image = format!("ppt/{}", target.trim_start_matches("../"));
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        if f.name() == "ppt/slides/slide1.xml" {
            d = slide.clone().into_bytes();
        } else if f.name() == image {
            d = SVG.as_bytes().to_vec();
        }
        out.start_file(f.name(), o).expect("start");
        out.write_all(&d).expect("write");
    }
    let bytes = out.finish().expect("finish").into_inner();

    let q = deckcraft_pptx::import(&bytes).expect("import");
    let shape = q.slides[0].shapes.iter().find(|s| s.name == "Graphic 11").expect("the picture is there");
    let ShapeKind::Picture { fill } = &shape.kind else { panic!("a picture, not {:?}", shape.kind) };
    let item = q.media.iter().find(|m| m.id == fill.media).expect("its image");
    assert_eq!(item.content_type, "image/svg+xml");
    assert!(String::from_utf8_lossy(&item.data).contains("<svg"));
}
