//! Navigation on the master, as beamer themes draw it: the deck's sections in a bar or a list with
//! the slide's own marked, or a line growing as the talk goes on ([`deckcraft_model::nav`]); and
//! deck fields (slide count, talk title, speaker, section name) for footers.

use std::sync::Arc;

use deckcraft_color::{ColorTransform, SchemeSlot};
use deckcraft_geom::Xfrm;
use deckcraft_model::nav::{self, Nav};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::text::{Align, Anchor, BodyProps, ParaProps, Paragraph, Run, RunKind, RunProps, TextBody};
use deckcraft_model::{Geom, Shape, ShapeId};
use serde_json::{Value, json};

use super::{CommandSpec, NO_ID_SPACE, bad, cmd, has_doc, has_slide};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "navigation.sections",
            "Section Bar",
            ["Design", "Navigation"],
            None,
            "{rect?: [x, y, w, h] (default: a band along the top), master?: index} → {id} : the deck's sections in one line on the master, the slide's own in bold; every slide shows it filled in for itself",
            has_doc,
            |s, p| add(s, p, Nav::Row)
        ),
        cmd!(
            "navigation.sectionList",
            "Section List",
            ["Design", "Navigation"],
            None,
            "{rect?: [x, y, w, h] (default: down the left edge), master?: index} → {id} : the deck's sections one under the other on the master, the slide's own in bold",
            has_doc,
            |s, p| add(s, p, Nav::Column)
        ),
        cmd!(
            "navigation.progress",
            "Progress Line",
            ["Design", "Navigation"],
            None,
            "{rect?: [x, y, w, h] (default: a thin line along the foot), master?: index} → {id} : a line in the main colour on the master, as long on each slide as the share of the talk shown so far",
            has_doc,
            |s, p| add(s, p, Nav::Progress)
        ),
        cmd!(
            "navigation.remove",
            "Remove Navigation",
            ["Design", "Navigation"],
            None,
            "{master?: index} → {removed} : takes the section bars, section lists and progress lines off the master and its layouts",
            has_doc,
            remove
        ),
        cmd!(
            "insert.slideCount",
            "Slide Count",
            ["Insert", "Text"],
            None,
            "{} → {id?} : the number of the deck's last slide, where text is being edited, else in a new text box",
            has_slide,
            |s, _| field(s, "decktex.total", "N")
        ),
        cmd!(
            "insert.talkTitle",
            "Talk Title",
            ["Insert", "Text"],
            None,
            "{} → {id?} : the deck's title (File ▸ Properties), where text is being edited, else in a new text box",
            has_slide,
            |s, _| field(s, "decktex.title", "Title of the talk")
        ),
        cmd!(
            "insert.speaker",
            "Speaker",
            ["Insert", "Text"],
            None,
            "{} → {id?} : the deck's author (File ▸ Properties), where text is being edited, else in a new text box",
            has_slide,
            |s, _| field(s, "decktex.author", "Speaker")
        ),
        cmd!(
            "insert.sectionName",
            "Section Name",
            ["Insert", "Text"],
            None,
            "{} → {id?} : the name of the slide's section, where text is being edited, else in a new text box",
            has_slide,
            |s, _| field(s, "decktex.section", "Section")
        ),
    ]
}

/// The master index `p` names (`master`, default the first), checked against `count`.
fn master_index(p: &Value, count: usize, id: &str) -> Result<usize> {
    let i = p.get("master").and_then(Value::as_u64).map_or(0, |v| usize::try_from(v).unwrap_or(usize::MAX));
    if i < count { Ok(i) } else { Err(bad(id, format!("no master {i}; the deck has {count}"))) }
}

/// `rect` from `p`, else `default`.
fn rect(p: &Value, default: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let v: Option<Vec<f64>> = p.get("rect").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect());
    match v.as_deref() {
        Some([x, y, w, h]) if [*x, *y, *w, *h].iter().all(|v| v.is_finite()) && *w > 0.0 && *h > 0.0 => (*x, *y, *w, *h),
        _ => default,
    }
}

fn add(s: &mut Session, p: &Value, kind: Nav) -> Result<Value> {
    let id = match kind {
        Nav::Row => "navigation.sections",
        Nav::Column => "navigation.sectionList",
        Nav::Progress => "navigation.progress",
    };
    let size = s.doc()?.doc.slide_size;
    let (w, h) = (size.width, size.height);
    let (x, y, bw, bh) = rect(
        p,
        match kind {
            Nav::Row => (0.0, 0.0, w, h * 0.04),
            Nav::Column => (w * 0.015, h * 0.2, w * 0.15, h * 0.6),
            Nav::Progress => (0.0, h - 4.0, w, 4.0),
        },
    );
    let p = p.clone();
    s.edit(move |doc, _| {
        let mi = master_index(&p, doc.masters.len(), id)?;
        let shape_id = ShapeId(doc.alloc_id().ok_or_else(|| bad(id, NO_ID_SPACE))?);
        let text = ColorRef::scheme(SchemeSlot::Tx1);
        let here = RunProps { size: Some(11.0), bold: Some(true), fill: Some(Fill::solid(text.clone())), ..Default::default() };
        let other = RunProps { size: Some(11.0), fill: Some(Fill::solid(text.with(ColorTransform::Alpha(50_000)))), ..Default::default() };
        let mut shape = Shape {
            id: shape_id,
            name: match kind {
                Nav::Row => "Section Bar",
                Nav::Column => "Section List",
                Nav::Progress => "Progress Line",
            }
            .into(),
            xfrm: Some(Xfrm::new(x, y, bw, bh)),
            geom: Geom::preset("rect"),
            tags: vec![(nav::TAG.into(), kind.name().into())],
            ..Default::default()
        };
        if kind == Nav::Progress {
            shape.fill = Some(Fill::solid(ColorRef::scheme(SchemeSlot::Accent1)));
            shape.line = Some(Line::none());
        } else {
            let align = if kind == Nav::Row { Align::Center } else { Align::Left };
            let para = |t: &str, props: &RunProps| Paragraph {
                props: ParaProps { align: Some(align), ..Default::default() },
                runs: vec![Run::with(t, props.clone())],
                end_props: props.clone(),
                ..Default::default()
            };
            shape.text_box = true;
            shape.text = Some(TextBody {
                body: BodyProps { anchor: Some(if kind == Nav::Row { Anchor::Middle } else { Anchor::Top }), ..Default::default() },
                paragraphs: vec![para("This slide's section", &here), para("Other sections", &other)],
                ..Default::default()
            });
        }
        let master = Arc::make_mut(&mut doc.masters[mi]);
        // Over the master's other graphics, under its placeholders.
        let at = master.shapes.iter().position(|s| s.ph.is_some()).unwrap_or(master.shapes.len());
        master.shapes.insert(at, shape);
        Ok(json!({"id": shape_id.0}))
    })
}

fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    let p = p.clone();
    s.edit(move |doc, _| {
        let mi = master_index(&p, doc.masters.len(), "navigation.remove")?;
        let master = Arc::make_mut(&mut doc.masters[mi]);
        let before = master.shapes.len() + master.layouts.iter().map(|l| l.shapes.len()).sum::<usize>();
        master.shapes.retain(|s| nav::kind(s).is_none());
        for l in &mut master.layouts {
            l.shapes.retain(|s| nav::kind(s).is_none());
        }
        let after = master.shapes.len() + master.layouts.iter().map(|l| l.shapes.len()).sum::<usize>();
        Ok(json!({"removed": before - after}))
    })
}

/// Deck field `kind` (saved text `text`) at the caret, or in a new text box when no text is edited.
fn field(s: &mut Session, kind: &str, text: &str) -> Result<Value> {
    if s.doc()?.selection.text.is_some() {
        return super::text::insert_field(s, kind, text);
    }
    let size = s.doc()?.doc.slide_size;
    let mut shape = super::insert::new_text_box(Xfrm::new(size.width * 0.35, size.height * 0.45, size.width * 0.3, 30.0), "");
    if let Some(t) = shape.text.as_mut() {
        t.paragraphs = vec![Paragraph {
            runs: vec![Run { text: text.into(), props: RunProps::default(), kind: RunKind::Field { field: kind.into() } }],
            ..Default::default()
        }];
    }
    let id = super::insert::add_shape(s, "insert.field", shape, true)?;
    Ok(json!({"id": id}))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    #[test]
    fn navigation_added_to_the_master_follows_the_sections_and_comes_off_again() {
        let mut s = Session::with_new();
        for _ in 0..3 {
            s.execute("slide.new", &json!({"layout": "titleAndContent"})).unwrap();
        }
        let ids: Vec<_> = s.doc().unwrap().doc.slides.iter().map(|sl| sl.id).collect();
        s.edit(|doc, _| {
            doc.sections = vec![
                deckcraft_model::Section { name: "One".into(), slides: ids[..2].to_vec() },
                deckcraft_model::Section { name: "Two".into(), slides: ids[2..].to_vec() },
            ];
            Ok(())
        })
        .unwrap();
        s.execute("navigation.sections", &json!({})).unwrap();
        s.execute("navigation.progress", &json!({})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        let tex = crate::cmd::texexport::beamer(&doc, "t").tex;
        assert!(tex.contains("One") && tex.contains("Two"), "the .tex export lists the sections");
        let pptx = crate::cmd::file::save_bytes(&doc, "pptx").unwrap();
        let back = deckcraft_pptx::import(&pptx).unwrap();
        let bars = back.slides.iter().filter(|sl| sl.shapes.iter().any(|sh| sh.text.as_ref().is_some_and(|t| t.text().contains("Two")))).count();
        assert_eq!(bars, doc.slides.len(), "each PowerPoint slide carries its own section bar");
        let removed = s.execute("navigation.remove", &json!({})).unwrap();
        assert_eq!(removed["removed"], 2);
    }

    #[test]
    fn deck_fields_go_in_a_text_box_and_show_the_slides_values() {
        let mut s = Session::with_new();
        s.execute("file.properties", &json!({"title": "On delays"})).unwrap();
        s.execute("insert.talkTitle", &json!({})).unwrap();
        let doc = s.doc().unwrap().doc.clone();
        let placed = deckcraft_render::place_slide(&doc, 0);
        let shown: String = placed.texts.iter().flat_map(|t| &t.layout.runs).flat_map(|r| r.cells.iter().map(|(_, c)| *c)).collect();
        assert!(shown.contains("On delays"), "the slide shows the deck's title: {shown}");
    }
}
