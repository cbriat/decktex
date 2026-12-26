//! LaTeX boxes: text boxes whose whole text TeX typesets (deckcraft-tex), and the deck's LaTeX
//! settings (preamble, beamer page size).

use std::time::Duration;

use deckcraft_geom::Xfrm;
use deckcraft_model::LatexDeck;
use deckcraft_model::text::{LatexText, TextBody};
use deckcraft_model::{Geom, Shape, Size};
use serde_json::{Value, json};

use super::insert::add_shape;
use super::{CommandSpec, always, bad, cmd, edit_shapes, f64_param, has_slide, id_param, rect_param, str_param};
use crate::{Result, Session};

/// beamer's paper: 160 × 90 mm (16:9), 160 × 100 mm (16:10), 128 × 96 mm (4:3), in PostScript points.
const BP_PER_MM: f64 = 72.0 / 25.4;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "latex.setup",
            "LaTeX Deck",
            ["Insert", "LaTeX"],
            None,
            "{aspect?: \"16:9\"|\"16:10\"|\"4:3\" (beamer page size, default 16:9), preamble?: string}",
            always,
            setup
        ),
        cmd!(
            "latex.insertBox",
            "LaTeX Box",
            ["Insert", "LaTeX"],
            None,
            "{rect?: [x,y,w,h] pt, source?: string (LaTeX), size?: number (TeX pt, default 11)}",
            has_slide,
            insert_box
        ),
        cmd!("latex.setSource", "Edit LaTeX", [], None, "{id?: shape id (default: selection), source: string}", has_slide, set_source),
        cmd!("latex.setSize", "LaTeX Type Size", [], None, "{id?: shape id (default: selection), size: number (TeX pt)}", has_slide, set_size),
        cmd!(noundo "latex.edit", "Edit LaTeX…", [], None, "{id?: shape id (default: selection)} (opens the LaTeX editor)", has_slide, edit),
        cmd!(noundo "latex.editPreamble", "LaTeX Preamble…", ["Insert", "LaTeX"], None, "{} (opens the preamble editor)", always, edit_preamble),
        cmd!(
            noundo "latex.fit",
            "Fit LaTeX Boxes",
            [],
            None,
            "{} (each LaTeX box whose typeset result is current takes TeX's height plus its insets) → {changed}",
            has_slide,
            fit
        ),
        cmd!("latex.setPreamble", "LaTeX Preamble", [], None, "{preamble: string (empty: the default)}", always, set_preamble),
        cmd!(query "latex.preamble", "LaTeX Preamble", [], None, "{} → {preamble, default: bool}", always, get_preamble),
        cmd!(
            query "latex.status",
            "LaTeX Box Status",
            [],
            None,
            "{id?: shape id (default: selection), wait?: seconds} → {state: current|previous|pending|failed, width, height, depth (pt), messages: [{error, line, text}]}",
            has_slide,
            status
        ),
    ]
}

fn setup(s: &mut Session, p: &Value) -> Result<Value> {
    let (w, h) = match str_param(p, "aspect").unwrap_or("16:9") {
        "16:9" | "169" => (160.0, 90.0),
        "16:10" | "1610" => (160.0, 100.0),
        "4:3" | "43" => (128.0, 96.0),
        other => return Err(bad("latex.setup", format!("unknown aspect `{other}`: use 16:9, 16:10 or 4:3"))),
    };
    let preamble = str_param(p, "preamble").map(str::to_owned);
    // Through the slide-size command, so masters, layouts and slides are scaled to the new page.
    s.execute("design.slideSize", &json!({"w": w * BP_PER_MM, "h": h * BP_PER_MM, "scale": "ensureFit"}))?;
    s.edit(|doc, _| {
        let deck = doc.latex.get_or_insert_with(LatexDeck::default);
        if let Some(pre) = preamble {
            deck.preamble = pre;
        }
        Ok(json!({"width": doc.slide_size.width, "height": doc.slide_size.height}))
    })
}

fn latex_box(rect: Xfrm, source: &str, size: f64) -> Shape {
    let mut body = TextBody::from_text(source);
    body.body.wrap = Some(true);
    body.latex = Some(LatexText { source: source.to_owned(), size_pt: size });
    Shape { xfrm: Some(rect), text_box: true, fill: None, text: Some(body), geom: Geom::preset("rect"), name: String::new(), ..Default::default() }
}

fn insert_box(s: &mut Session, p: &Value) -> Result<Value> {
    let source = str_param(p, "source").unwrap_or("");
    let size = f64_param(p, "size").unwrap_or(11.0);
    let rect = match rect_param(p, "rect") {
        Some(r) => r,
        None => {
            let slide = s.active().map(|d| d.doc.slide_size).unwrap_or(Size { width: 960.0, height: 540.0 });
            let w = slide.width * 0.8;
            Xfrm::new((slide.width - w) / 2.0, slide.height * 0.25, w, slide.height * 0.2)
        }
    };
    let id = add_shape(s, "latex.insertBox", latex_box(rect, source, size), true)?;
    if source.is_empty() {
        s.ui_requests.push(crate::UiRequest::Dialog { id: "latex".into(), params: json!({"id": id}) });
    }
    Ok(json!({"id": id}))
}

fn target(p: &Value, cmd: &str) -> Result<Value> {
    // `edit_shapes` reads `ids`; accept a single `id` too.
    Ok(match id_param(p, "id", cmd)? {
        Some(id) => json!({"ids": [id]}),
        None => json!({}),
    })
}

fn set_source(s: &mut Session, p: &Value) -> Result<Value> {
    let source = str_param(p, "source").ok_or_else(|| bad("latex.setSource", "`source` is required"))?.to_owned();
    edit_shapes(s, &target(p, "latex.setSource")?, "latex.setSource", |sh| {
        let body = sh.text.get_or_insert_with(TextBody::default);
        let latex = body.latex.get_or_insert_with(LatexText::default);
        latex.source.clone_from(&source);
        body.paragraphs = TextBody::from_text(&source).paragraphs;
        Ok(())
    })
}

fn set_size(s: &mut Session, p: &Value) -> Result<Value> {
    let size = f64_param(p, "size").ok_or_else(|| bad("latex.setSize", "`size` is required"))?;
    let (lo, hi) = LatexText::SIZE_RANGE;
    if !(lo..=hi).contains(&size) {
        return Err(bad("latex.setSize", format!("`size` must be between {lo} and {hi} pt")));
    }
    edit_shapes(s, &target(p, "latex.setSize")?, "latex.setSize", |sh| {
        let latex = sh.text.as_mut().and_then(|b| b.latex.as_mut()).ok_or_else(|| bad("latex.setSize", "not a LaTeX box"))?;
        latex.size_pt = size;
        Ok(())
    })
}

fn edit(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "latex.edit";
    let st = s.active().ok_or_else(|| bad(cmd, "no document"))?;
    let id = match id_param(p, "id", cmd)? {
        Some(id) => id,
        None => *st.selection.shapes.first().ok_or_else(|| bad(cmd, "no shape selected"))?,
    };
    let is_latex = st
        .doc
        .slides
        .iter()
        .filter_map(|sl| deckcraft_model::find_shape(&sl.shapes, id))
        .any(|sh| sh.text.as_ref().is_some_and(|b| b.latex.is_some()));
    if !is_latex {
        return Err(bad(cmd, "not a LaTeX box"));
    }
    s.ui_requests.push(crate::UiRequest::Dialog { id: "latex".into(), params: json!({"id": id}) });
    Ok(json!({"id": id}))
}

/// How far a box's height may drift from TeX's before it is fitted again, in points.
const FIT_TOLERANCE: f64 = 0.25;

fn fit(s: &mut Session, _p: &Value) -> Result<Value> {
    let doc = &s.active().ok_or_else(|| bad("latex.fit", "no document"))?.doc;
    let mut wanted: Vec<(deckcraft_model::ShapeId, f64)> = Vec::new();
    for slide in &doc.slides {
        deckcraft_model::walk(&slide.shapes, &mut |sh, _| {
            if let (Some(deckcraft_tex::Lookup::Current(t, _)), Some(x)) = (deckcraft_tex::lookup_shape(sh), sh.xfrm.as_ref()) {
                let h = t.height + t.depth + deckcraft_tex::vertical_insets(sh);
                if (x.h - h).abs() > FIT_TOLERANCE {
                    wanted.push((sh.id, h));
                }
            }
        });
    }
    if wanted.is_empty() {
        return Ok(json!({"changed": 0}));
    }
    let n = wanted.len();
    s.edit(|doc, _| {
        for slide in &mut doc.slides {
            let slide = std::sync::Arc::make_mut(slide);
            for (id, h) in &wanted {
                if let Some(sh) = deckcraft_model::find_shape_mut(&mut slide.shapes, *id)
                    && let Some(x) = sh.xfrm.as_mut()
                {
                    x.h = *h;
                }
            }
        }
        Ok(json!({"changed": n}))
    })
}

fn edit_preamble(s: &mut Session, _p: &Value) -> Result<Value> {
    s.ui_requests.push(crate::UiRequest::Dialog { id: "latexPreamble".into(), params: json!({}) });
    Ok(Value::Null)
}

fn set_preamble(s: &mut Session, p: &Value) -> Result<Value> {
    let preamble = str_param(p, "preamble").ok_or_else(|| bad("latex.setPreamble", "`preamble` is required"))?.to_owned();
    s.edit(|doc, _| {
        doc.latex.get_or_insert_with(LatexDeck::default).preamble = preamble;
        Ok(json!({"changed": true}))
    })
}

fn get_preamble(s: &mut Session, _p: &Value) -> Result<Value> {
    let doc = &s.active().ok_or_else(|| bad("latex.preamble", "no document"))?.doc;
    let own = doc.latex.as_ref().is_some_and(|l| !l.preamble.trim().is_empty());
    Ok(json!({"preamble": deckcraft_tex::preamble(doc), "default": !own}))
}

fn status(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "latex.status";
    let st = s.active().ok_or_else(|| bad(cmd, "no document"))?;
    let id = match id_param(p, "id", cmd)? {
        Some(id) => id,
        None => *st.selection.shapes.first().ok_or_else(|| bad(cmd, "no shape selected"))?,
    };
    let doc = &st.doc;
    let mut shape = None;
    for slide in &doc.slides {
        if let Some(sh) = deckcraft_model::find_shape(&slide.shapes, id) {
            shape = Some(sh);
            break;
        }
    }
    let shape = shape.ok_or_else(|| bad(cmd, "no such shape"))?;
    deckcraft_tex::request(doc);
    if let Some(secs) = f64_param(p, "wait").filter(|s| *s > 0.0) {
        deckcraft_tex::wait_idle(Duration::from_secs_f64(secs.min(600.0)));
    }
    let found = deckcraft_tex::lookup_shape(shape).ok_or_else(|| bad(cmd, "not a LaTeX box"))?;
    let state = match &found {
        deckcraft_tex::Lookup::Current(..) => "current",
        deckcraft_tex::Lookup::Previous(..) => "previous",
        deckcraft_tex::Lookup::Pending => "pending",
        deckcraft_tex::Lookup::Failed(..) => "failed",
    };
    let messages: Vec<Value> = found.messages().iter().map(|m| json!({"error": m.error, "line": m.line, "text": m.text})).collect();
    let mut out = json!({"id": id, "state": state, "messages": messages});
    if let Some(t) = found.tex() {
        out["width"] = json!(t.width);
        out["height"] = json!(t.height);
        out["depth"] = json!(t.depth);
        out["paths"] = json!(t.items.len());
    }
    Ok(out)
}
