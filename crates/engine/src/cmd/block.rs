//! Blocks, as beamer has them: a box with a coloured title bar over a lightly tinted body. A
//! block is a two-row table (the title, then the body) tagged with its kind: a plain block in the
//! theme's main colour, an alert block in red, an example block in green, or a theorem-like
//! environment (theorem, lemma, definition…). The LaTeX export writes the matching environment.

use deckcraft_color::{ColorTransform, Rgba, SchemeSlot};
use deckcraft_geom::Xfrm;
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::table::{Cell, Row, Table};
use deckcraft_model::text::{Paragraph, Run, RunKind, RunProps, TextBody};
use deckcraft_model::{Shape, ShapeKind};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, has_slide, rect_param, str_param};
use crate::{Result, Session};

/// The tag a block's table carries: its kind.
pub(crate) const TAG: &str = "DECKTEX_BLOCK";

/// The kinds of block: key, title it starts with, and the LaTeX environment.
pub(crate) const KINDS: [(&str, &str, &str); 10] = [
    ("block", "Block title", "block"),
    ("alert", "Alert", "alertblock"),
    ("example", "Example", "exampleblock"),
    ("theorem", "Theorem", "theorem"),
    ("lemma", "Lemma", "lemma"),
    ("proposition", "Proposition", "proposition"),
    ("corollary", "Corollary", "corollary"),
    ("definition", "Definition", "definition"),
    ("remark", "Remark", "remark"),
    ("proof", "Proof", "proof"),
];

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "insert.block",
            "Block",
            ["Insert", "Blocks"],
            None,
            "{kind?: block|alert|example|theorem|lemma|proposition|corollary|definition|remark|proof, title?, text?, rect?} → {id} : a block, as beamer's: a coloured title bar over a tinted body (a two-row table)",
            has_slide,
            insert
        ),
        cmd!(
            "block.kind",
            "Block Kind",
            ["Insert", "Blocks"],
            None,
            "{kind, id?} : the selected block becomes another kind (its colours, and its title when it was the kind's own)",
            has_slide,
            set_kind
        ),
    ]
}

/// The kind's entry of [`KINDS`].
pub(crate) fn kind(key: &str) -> Option<(&'static str, &'static str, &'static str)> {
    KINDS.iter().copied().find(|(k, ..)| k.eq_ignore_ascii_case(key.trim()))
}

/// The kind of block `shape` is, when it is one.
pub(crate) fn kind_of(shape: &Shape) -> Option<(&'static str, &'static str, &'static str)> {
    let tag = shape.tags.iter().find(|(k, _)| k == TAG)?;
    matches!(shape.kind, ShapeKind::Table(_)).then_some(())?;
    kind(&tag.1)
}

/// A kind's title colour: the theme's main colour, red for alerts, green for examples.
fn title_colour(key: &str) -> ColorRef {
    match key {
        "alert" => ColorRef::rgb(Rgba { r: 0xBF, g: 0, b: 0, a: 255 }),
        "example" => ColorRef::rgb(Rgba { r: 0, g: 0x80, b: 0, a: 255 }),
        _ => ColorRef::scheme(SchemeSlot::Accent1),
    }
}

/// A body's tint: a fifth of the title colour, the rest white.
fn body_colour(key: &str) -> ColorRef {
    title_colour(key).with(ColorTransform::LumMod(20000)).with(ColorTransform::LumOff(80000))
}

/// Paints the cells of block `t` as kind `key`: the title cell filled and its text white and
/// bold, the body tinted; no borders.
fn paint(t: &mut Table, key: &str) {
    for (r, row) in t.rows.iter_mut().enumerate() {
        for cell in &mut row.cells {
            cell.fill = Some(Fill::solid(if r == 0 { title_colour(key) } else { body_colour(key) }));
            cell.borders = [Some(Line::none()), Some(Line::none()), Some(Line::none()), Some(Line::none())];
            if r == 0 {
                for p in &mut cell.text.paragraphs {
                    for run in &mut p.runs {
                        run.props.bold = Some(true);
                        run.props.fill = Some(Fill::solid(ColorRef::scheme(SchemeSlot::Lt1)));
                    }
                    p.end_props.bold = Some(true);
                    p.end_props.fill = Some(Fill::solid(ColorRef::scheme(SchemeSlot::Lt1)));
                }
            }
        }
    }
}

fn text_cell(text: &str, size: f64) -> Cell {
    let mut cell = Cell::new("");
    cell.text = TextBody {
        paragraphs: text
            .split('\n')
            .map(|line| {
                let props = RunProps { size: Some(size), ..Default::default() };
                Paragraph {
                    runs: vec![Run { text: line.to_owned(), props: props.clone(), kind: RunKind::Text }],
                    end_props: props,
                    ..Default::default()
                }
            })
            .collect(),
        ..Default::default()
    };
    cell
}

/// A block of kind `key` (one of [`KINDS`]) in `rect`: its title paragraphs in the coloured bar, its
/// body paragraphs under it. Row heights are split as the title's `title_h` and the rest.
pub(crate) fn block_shape(key: &str, title: Vec<Paragraph>, body: Vec<Paragraph>, rect: Xfrm, title_h: f64) -> Shape {
    let key = kind(key).map_or("block", |k| k.0);
    let mut title_cell = Cell::new("");
    title_cell.text = TextBody { paragraphs: title, ..Default::default() };
    let mut body_cell = Cell::new("");
    body_cell.text = TextBody { paragraphs: body, ..Default::default() };
    let mut t = Table {
        cols: vec![rect.w],
        rows: vec![Row { height: title_h, cells: vec![title_cell] }, Row { height: (rect.h - title_h).max(20.0), cells: vec![body_cell] }],
        style: "none".into(),
        first_row: false,
        band_row: false,
        ..Default::default()
    };
    paint(&mut t, key);
    Shape { xfrm: Some(rect), kind: ShapeKind::Table(t), tags: vec![(TAG.to_owned(), key.to_owned())], ..Default::default() }
}

fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    let key = str_param(p, "kind").unwrap_or("block");
    let (key, default_title, _) = kind(key).ok_or_else(|| bad("insert.block", format!("unknown kind `{key}`")))?;
    let title = str_param(p, "title").unwrap_or(default_title);
    let text = str_param(p, "text").unwrap_or("");
    let size = s.doc()?.doc.slide_size;
    let rect = rect_param(p, "rect").unwrap_or(Xfrm::new(size.width * 0.1, size.height * 0.3, size.width * 0.55, 120.0));
    let title_h = 30.0_f64.min(rect.h / 2.0);
    let mut t = Table {
        cols: vec![rect.w],
        rows: vec![
            Row { height: title_h, cells: vec![text_cell(title, 16.0)] },
            Row { height: (rect.h - title_h).max(20.0), cells: vec![text_cell(text, 16.0)] },
        ],
        style: "none".into(),
        first_row: false,
        band_row: false,
        ..Default::default()
    };
    paint(&mut t, key);
    let shape = Shape { xfrm: Some(rect), kind: ShapeKind::Table(t), tags: vec![(TAG.to_owned(), key.to_owned())], ..Default::default() };
    let id = super::insert::add_shape(s, "insert.block", shape, true)?;
    Ok(json!({"id": id}))
}

fn set_kind(s: &mut Session, p: &Value) -> Result<Value> {
    let wanted = str_param(p, "kind").unwrap_or("");
    let (key, title, _) = kind(wanted).ok_or_else(|| bad("block.kind", format!("unknown kind `{wanted}`")))?;
    super::edit_shapes(s, p, "block.kind", move |sh| {
        let Some(old) = kind_of(sh) else { return Ok(()) };
        if let ShapeKind::Table(t) = &mut sh.kind {
            // A title that was the old kind's own becomes the new kind's.
            if let Some(cell) = t.rows.first_mut().and_then(|r| r.cells.first_mut())
                && cell.text.text() == old.1
                && let Some(run) = cell.text.paragraphs.first_mut().and_then(|p| p.runs.first_mut())
            {
                run.text = title.to_owned();
            }
            paint(t, key);
        }
        if let Some(tag) = sh.tags.iter_mut().find(|(k, _)| k == TAG) {
            tag.1 = key.to_owned();
        }
        Ok(())
    })?;
    Ok(json!({"kind": key}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn title_and_fill(s: &Session, id: u64) -> (String, Option<deckcraft_model::Fill>) {
        let doc = s.doc().unwrap();
        let sh = doc.doc.slides[0].shapes.iter().find(|sh| u64::from(sh.id.0) == id).unwrap();
        let deckcraft_model::ShapeKind::Table(t) = &sh.kind else { panic!("a block is a table") };
        let cell = &t.rows[0].cells[0];
        (cell.text.text(), cell.fill.clone())
    }

    #[test]
    fn blocks_take_their_kind_colours_and_export_as_beamer_environments() {
        let mut s = Session::with_new();
        let block = s.execute("insert.block", &json!({"text": "Body"})).unwrap()["id"].as_u64().unwrap();
        let alert = s.execute("insert.block", &json!({"kind": "alert", "title": "Careful"})).unwrap()["id"].as_u64().unwrap();
        let (_, block_fill) = title_and_fill(&s, block);
        let (_, alert_fill) = title_and_fill(&s, alert);
        assert_ne!(block_fill, alert_fill, "an alert block has its own colour");
        // Another kind: the kind's own title follows; a title of one's own stays.
        s.execute("edit.select", &json!({"ids": [block]})).unwrap();
        s.execute("block.kind", &json!({"kind": "proposition"})).unwrap();
        assert_eq!(title_and_fill(&s, block).0, "Proposition");
        s.execute("edit.select", &json!({"ids": [alert]})).unwrap();
        s.execute("block.kind", &json!({"kind": "example"})).unwrap();
        assert_eq!(title_and_fill(&s, alert).0, "Careful");
        // The kind survives PowerPoint.
        let back = deckcraft_pptx::import(&deckcraft_pptx::export(&s.doc().unwrap().doc).unwrap()).unwrap();
        let kinds: Vec<String> =
            back.slides[0].shapes.iter().filter_map(|sh| sh.tags.iter().find(|(k, _)| k == super::TAG).map(|(_, v)| v.clone())).collect();
        assert!(kinds.contains(&"proposition".to_owned()) && kinds.contains(&"example".to_owned()), "{kinds:?}");
        // LaTeX: the environments, a proposition beamer lacks defined, colours set.
        let tex = crate::cmd::texexport::beamer(&s.doc().unwrap().doc, "deck").tex;
        assert!(tex.contains("\\begin{proposition}") && tex.contains("\\begin{exampleblock}{Careful}"), "{tex}");
        assert!(tex.contains("\\newtheorem{proposition}[theorem]{Proposition}"));
        assert!(tex.contains("\\setbeamercolor{block title example}"));
    }
}
