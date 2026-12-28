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
            "{aspect?: \"16:9\"|\"16:10\"|\"4:3\" (beamer page size, default 16:9), font?: \"sans\"|\"serif\" (Latin Modern Sans as beamer, or Latin Modern Roman), preamble?: string}",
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
    let family = match str_param(p, "font") {
        None => None,
        Some("sans") => Some(deckcraft_tex::SANS_FAMILY),
        Some("serif") => Some(deckcraft_tex::SERIF_FAMILY),
        Some(other) => return Err(bad("latex.setup", format!("unknown font `{other}`: use sans or serif"))),
    };
    // Through the slide-size command, so masters, layouts and slides are scaled to the new page.
    s.execute("design.slideSize", &json!({"w": w * BP_PER_MM, "h": h * BP_PER_MM, "scale": "ensureFit"}))?;
    s.edit(|doc, _| {
        let deck = doc.latex.get_or_insert_with(LatexDeck::default);
        if let Some(pre) = preamble {
            deck.preamble = pre;
        }
        // Text in LaTeX's fonts when asked: beamer's sans serif or LaTeX's serif.
        if let Some(family) = family {
            for m in &mut doc.masters {
                let m = std::sync::Arc::make_mut(m);
                m.theme.fonts.major.latin = family.to_owned();
                m.theme.fonts.minor.latin = family.to_owned();
            }
        }
        Ok(json!({"width": doc.slide_size.width, "height": doc.slide_size.height}))
    })
}

pub(crate) fn latex_box(rect: Xfrm, source: &str, size: f64) -> Shape {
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

// ---------------------------------------------------------------------------------------------
// Equations in text: `$…$` in the line, `$$…$$` on a line of its own.

use deckcraft_model::edit as ed;
use deckcraft_model::text::{Align, Run, RunKind};

/// Equation commands.
pub fn equation_specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "text.insertEquation",
            "Equation",
            ["Insert", "Symbols"],
            Some("Alt+="),
            "{latex?: string (LaTeX, without $), display?: bool (on a line of its own, centred), edit?: bool (open the editor; default when latex is empty), caret?: number (the editor's caret, a character index in latex)} → {id, para, ch}; at the caret of the text being edited, else in a new text box",
            has_slide,
            insert_equation
        ),
        cmd!(
            "text.setEquation",
            "Edit Equation",
            [],
            None,
            "{id: shape id, para, ch: the equation's paragraph and character, latex?: string, display?: bool, numbered?: bool (a displayed equation's number; \\label{…} in the LaTeX numbers it too)}",
            has_slide,
            set_equation
        ),
        cmd!(
            query "text.equation",
            "Equation",
            [],
            None,
            "{id, para, ch} → {latex, display, numbered, number, sans, state: typeset|pending|failed, messages}",
            has_slide,
            get_equation
        ),
        cmd!(
            "text.convertMath",
            "Convert Imported Equations to LaTeX",
            ["Insert", "LaTeX"],
            None,
            "{all?: bool (every slide; default: the selected shapes, else every slide)} → {converted, failed}: Office equations (OMML) read from PowerPoint or Word files become LaTeX equations",
            has_slide,
            convert_math
        ),
        cmd!(noundo "text.editEquation", "Edit Equation…", [], None, "{id, para, ch} (opens the equation editor)", has_slide, edit_equation),
    ]
}

fn equation_run(latex: &str, display: bool, props: deckcraft_model::RunProps) -> Run {
    Run { text: latex.to_owned(), props, kind: RunKind::Equation { latex: latex.to_owned(), display, numbered: false } }
}

/// The run of the equation, LaTeX or imported, at (`para`, `ch`) of `body`.
fn equation_or_math_at(body: &mut TextBody, para: usize, ch: usize) -> Option<&mut Run> {
    let p = body.paragraphs.get_mut(para)?;
    let mut at = 0;
    for r in &mut p.runs {
        if at == ch && matches!(r.kind, RunKind::Equation { .. } | RunKind::Math { .. }) {
            return Some(r);
        }
        at += r.char_len();
        if at > ch {
            return None;
        }
    }
    None
}

/// The run of the equation at (`para`, `ch`) of `body`.
pub(crate) fn equation_at(body: &mut TextBody, para: usize, ch: usize) -> Option<&mut Run> {
    let p = body.paragraphs.get_mut(para)?;
    let mut at = 0;
    for r in &mut p.runs {
        let n = r.char_len();
        if at == ch && matches!(r.kind, RunKind::Equation { .. }) {
            return Some(r);
        }
        at += n;
        if at > ch {
            return None;
        }
    }
    None
}

fn insert_equation(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "text.insertEquation";
    let latex = str_param(p, "latex").unwrap_or("").trim().trim_matches('$').to_owned();
    let display = p.get("display").and_then(Value::as_bool).unwrap_or(false);
    if s.doc()?.selection.text.is_none() {
        // No caret: a new text box to hold it, edited at once.
        s.execute("insert.textBox", &json!({}))?;
        if s.doc()?.selection.text.is_none() {
            return Err(bad(cmd, "there is no text to put the equation in"));
        }
    }
    let shape = s.doc()?.selection.text.as_ref().map(|t| t.shape).ok_or_else(|| bad(cmd, "no text"))?;
    let at = super::text::edit_text(s, move |body, t| {
        let (a, b) = t.ordered();
        let mut at = ed::delete(body, a, b);
        let props = ed::props_at(body, at);
        if display && at.1 > 0 {
            at = ed::insert(body, at, "\n", Some(props.clone()));
        }
        let src = TextBody {
            paragraphs: vec![deckcraft_model::text::Paragraph { runs: vec![equation_run(&latex, display, props.clone())], ..Default::default() }],
            ..Default::default()
        };
        let mut c = ed::insert_body(body, at, &src);
        if display {
            let rest = body.paragraphs.get(c.0).map_or(0, deckcraft_model::text::Paragraph::char_len);
            if let Some(par) = body.paragraphs.get_mut(at.0) {
                display_paragraph(par, true);
            }
            // `$$…$$` ends its line: what follows starts a new one, aligned as before.
            let _ = rest;
            c = ed::insert(body, c, "\n", Some(props));
            if let Some(par) = body.paragraphs.get_mut(c.0) {
                display_paragraph(par, false);
            }
        }
        t.anchor = c;
        t.caret = c;
        at
    })?;
    let edit = p.get("edit").and_then(Value::as_bool).unwrap_or_else(|| str_param(p, "latex").is_none_or(|l| l.trim().is_empty()));
    if edit {
        let mut params = json!({"id": shape, "para": at.0, "ch": at.1});
        if let Some(caret) = p.get("caret").and_then(Value::as_u64) {
            params["caret"] = json!(caret);
        }
        s.ui_requests.push(crate::UiRequest::Dialog { id: "equation".into(), params });
    }
    Ok(json!({"id": shape, "para": at.0, "ch": at.1}))
}

/// A displayed equation's paragraph: centred, with a little space above and below as beamer
/// leaves around displays (`\abovedisplayskip`); `false` makes it an ordinary paragraph again.
fn display_paragraph(par: &mut deckcraft_model::text::Paragraph, display: bool) {
    use deckcraft_model::text::Spacing;
    par.props.align = display.then_some(Align::Center);
    par.props.space_before = display.then_some(Spacing::Pct(0.3));
    par.props.space_after = display.then_some(Spacing::Pct(0.3));
}

fn location(p: &Value, cmd: &str) -> Result<(deckcraft_model::ShapeId, usize, usize)> {
    let id = id_param(p, "id", cmd)?.ok_or_else(|| bad(cmd, "`id` is required"))?;
    let n = |k: &str| p.get(k).and_then(Value::as_u64).and_then(|v| usize::try_from(v).ok()).ok_or_else(|| bad(cmd, format!("`{k}` is required")));
    Ok((id, n("para")?, n("ch")?))
}

fn set_equation(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "text.setEquation";
    let (id, para, ch) = location(p, cmd)?;
    let latex = str_param(p, "latex").map(|l| l.trim().trim_matches('$').to_owned());
    let display = p.get("display").and_then(Value::as_bool);
    let numbered = p.get("numbered").and_then(Value::as_bool);
    edit_shapes(s, &json!({"ids": [id]}), cmd, |sh| {
        let body = sh.text.as_mut().ok_or_else(|| bad(cmd, "the shape has no text"))?;
        let run = equation_at(body, para, ch).ok_or_else(|| bad(cmd, "no equation there"))?;
        if let RunKind::Equation { latex: l, display: d, numbered: n } = &mut run.kind {
            if let Some(new) = &latex {
                l.clone_from(new);
                run.text.clone_from(new);
            }
            if let Some(v) = display {
                *d = v;
            }
            if let Some(v) = numbered {
                *n = v;
            }
        }
        if let (Some(v), Some(par)) = (display, body.paragraphs.get_mut(para)) {
            display_paragraph(par, v);
        }
        Ok(())
    })
}

fn get_equation(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "text.equation";
    let (id, para, ch) = location(p, cmd)?;
    let doc = &s.active().ok_or_else(|| bad(cmd, "no document"))?.doc;
    let slide = doc.slides.iter().find(|sl| deckcraft_model::find_shape(&sl.shapes, id).is_some()).ok_or_else(|| bad(cmd, "no such shape"))?;
    let sh = deckcraft_model::find_shape(&slide.shapes, id).ok_or_else(|| bad(cmd, "no such shape"))?;
    let mut body = sh.text.clone().ok_or_else(|| bad(cmd, "the shape has no text"))?;
    let run = equation_at(&mut body, para, ch).ok_or_else(|| bad(cmd, "no equation there"))?.clone();
    let RunKind::Equation { latex, display, numbered } = &run.kind else { return Err(bad(cmd, "no equation there")) };
    // Typeset as the layout typesets it: at the run's resolved size, with the preamble of its font.
    let ctx = deckcraft_model::resolve::Ctx::for_slide(doc, slide).ok_or_else(|| bad(cmd, "the slide has no master"))?;
    let rp = body.paragraphs.get(para).map(|par| deckcraft_model::resolve::run(&ctx, sh, par, &run.props)).unwrap_or_default();
    let size = rp.size.unwrap_or(18.0) * deckcraft_tex::TEX_PT_PER_BP;
    let sans = deckcraft_tex::is_sans_family(&deckcraft_model::resolve::font_family(&ctx, &rp));
    let preamble = deckcraft_tex::equation_preamble(doc, sans);
    let mut found = deckcraft_tex::equation(preamble, latex, size, *display);
    if let Some(secs) = f64_param(p, "wait").filter(|v| *v > 0.0) {
        deckcraft_tex::wait_idle(Duration::from_secs_f64(secs.min(600.0)));
        found = deckcraft_tex::equation(preamble, latex, size, *display);
    }
    let state = match &found {
        deckcraft_tex::EqLookup::Typeset(..) => "typeset",
        deckcraft_tex::EqLookup::Pending => "pending",
        deckcraft_tex::EqLookup::Failed(_) => "failed",
    };
    let messages: Vec<Value> = found.messages().iter().map(|m| json!({"error": m.error, "text": m.text})).collect();
    let number = deckcraft_tex::numbers::equation_numbers(doc).by_place.get(&(id.0, para, ch)).copied();
    let mut out =
        json!({"latex": latex, "display": display, "numbered": numbered, "number": number, "sans": sans, "state": state, "messages": messages});
    if let Some(t) = found.tex() {
        out["width"] = json!(t.width);
        out["height"] = json!(t.height);
        out["depth"] = json!(t.depth);
    }
    Ok(out)
}

/// An imported equation's run made a LaTeX equation. `false` when its OMML cannot be read.
fn convert_run(run: &mut Run) -> bool {
    let RunKind::Math { omml } = &run.kind else { return false };
    let Some((latex, display)) = deckcraft_text::omml_to_latex(omml) else { return false };
    run.text.clone_from(&latex);
    run.kind = RunKind::Equation { latex, display, numbered: false };
    true
}

/// Convert the imported equations of `body`: (converted, failed).
fn convert_body(body: &mut TextBody) -> (usize, usize) {
    let (mut ok, mut failed) = (0, 0);
    for p in &mut body.paragraphs {
        for r in &mut p.runs {
            if matches!(r.kind, RunKind::Math { .. }) {
                if convert_run(r) { ok += 1 } else { failed += 1 }
            }
        }
    }
    (ok, failed)
}

fn has_math(sh: &Shape) -> bool {
    sh.text.as_ref().is_some_and(|b| b.paragraphs.iter().any(|p| p.runs.iter().any(|r| matches!(r.kind, RunKind::Math { .. }))))
}

fn convert_math(s: &mut Session, p: &Value) -> Result<Value> {
    let selected: Vec<deckcraft_model::ShapeId> = s.active().map(|d| d.selection.shapes.clone()).unwrap_or_default();
    let all = p.get("all").and_then(Value::as_bool).unwrap_or(selected.is_empty());
    s.edit(|doc, _| {
        let (mut ok, mut failed) = (0, 0);
        for slide in &mut doc.slides {
            let mut ids = Vec::new();
            deckcraft_model::walk(&slide.shapes, &mut |sh, _| {
                if has_math(sh) && (all || selected.contains(&sh.id)) {
                    ids.push(sh.id);
                }
            });
            if ids.is_empty() {
                continue;
            }
            let slide = std::sync::Arc::make_mut(slide);
            for id in ids {
                if let Some(body) = deckcraft_model::find_shape_mut(&mut slide.shapes, id).and_then(|sh| sh.text.as_mut()) {
                    let (a, b) = convert_body(body);
                    ok += a;
                    failed += b;
                }
            }
        }
        Ok(json!({"converted": ok, "failed": failed}))
    })
}

fn edit_equation(s: &mut Session, p: &Value) -> Result<Value> {
    let (id, para, ch) = location(p, "text.editEquation")?;
    // An imported equation becomes a LaTeX equation first, so it can be edited as one.
    let imported = s
        .active()
        .and_then(|d| d.doc.slides.iter().find_map(|sl| deckcraft_model::find_shape(&sl.shapes, id)))
        .and_then(|sh| sh.text.clone())
        .is_some_and(|mut body| equation_or_math_at(&mut body, para, ch).is_some_and(|r| matches!(r.kind, RunKind::Math { .. })));
    if imported {
        edit_shapes(s, &json!({"ids": [id]}), "text.editEquation", |sh| {
            if let Some(run) = sh.text.as_mut().and_then(|b| equation_or_math_at(b, para, ch)) {
                convert_run(run);
            }
            Ok(())
        })?;
    }
    s.ui_requests.push(crate::UiRequest::Dialog { id: "equation".into(), params: json!({"id": id, "para": para, "ch": ch}) });
    Ok(Value::Null)
}

/// When the character just typed at `ch` closes `$…$` or `$$…$$` in paragraph `p`'s plain text:
/// the character range it spans (`start..ch`), its LaTeX and whether it is displayed. Not across
/// an equation, a field or a line break; `\$` is a dollar sign. `$` right after the opening `$`
/// or before the closing one must not be a space, and the formula must not be empty, so prices
/// ("$5 and $10") stay text; `$$` with nothing before it is the opening of a display.
pub(crate) fn dollar_span(p: &deckcraft_model::text::Paragraph, ch: usize) -> Option<(usize, usize, String, bool)> {
    let chars: Vec<char> = p.text().chars().take(ch).collect();
    if chars.len() != ch || ch < 3 || chars[ch - 1] != '$' {
        return None;
    }
    let barrier = |c: char| c == '\u{FFFC}' || c == '\u{b}';
    let dollar = |i: usize| chars.get(i) == Some(&'$') && (i == 0 || chars[i - 1] != '\\');
    if !dollar(ch - 1) {
        return None;
    }
    let text = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
    if ch >= 2 && dollar(ch - 2) {
        // A closing `$$`: find its opening `$$`.
        let mut i = ch.checked_sub(3)?;
        loop {
            if barrier(chars[i]) {
                return None;
            }
            if i >= 1 && dollar(i) && dollar(i - 1) {
                let body = text(i + 1, ch - 2);
                return (!body.trim().is_empty()).then(|| (i - 1, ch, body.trim().to_owned(), true));
            }
            i = i.checked_sub(1)?;
        }
    }
    // A closing `$`: find its opening `$`.
    let mut i = ch.checked_sub(2)?;
    loop {
        if barrier(chars[i]) {
            return None;
        }
        if dollar(i) {
            // `$$x$` is a display being typed, not an inline formula.
            if i >= 1 && dollar(i - 1) {
                return None;
            }
            let body = text(i + 1, ch - 1);
            let ok = !body.is_empty() && !body.starts_with(char::is_whitespace) && !body.ends_with(char::is_whitespace);
            return ok.then_some((i, ch, body, false));
        }
        i = i.checked_sub(1)?;
    }
}

/// After a `$` is typed: turn the `$…$` or `$$…$$` it closes into an equation. `true` when it did.
pub(crate) fn dollar_to_equation(s: &mut Session) -> Result<bool> {
    let Some(t) = s.doc()?.selection.text.clone() else { return Ok(false) };
    if t.anchor != t.caret {
        return Ok(false);
    }
    let found = {
        let st = s.doc()?;
        super::text::body_of(st, &t).and_then(|b| b.paragraphs.get(t.caret.0)).and_then(|p| dollar_span(p, t.caret.1))
    };
    let Some((start, end, latex, display)) = found else { return Ok(false) };
    let para = t.caret.0;
    super::text::edit_text(s, move |body, t| {
        let at = ed::delete(body, (para, start), (para, end));
        t.anchor = at;
        t.caret = at;
    })?;
    s.execute("text.insertEquation", &json!({"latex": latex, "display": display}))?;
    Ok(true)
}

#[cfg(test)]
mod dollar_tests {
    use super::dollar_span;
    use deckcraft_model::text::{Paragraph, Run};

    fn span(s: &str) -> Option<(usize, usize, String, bool)> {
        let p = Paragraph { runs: vec![Run::new(s)], ..Default::default() };
        dollar_span(&p, s.chars().count())
    }

    #[test]
    fn a_closing_dollar_makes_an_inline_equation() {
        assert_eq!(span("so $x^2$"), Some((3, 8, "x^2".into(), false)));
        assert_eq!(span("so $$\\int f$$"), Some((3, 13, "\\int f".into(), true)));
    }

    #[test]
    fn dollars_that_are_not_formulas_stay_text() {
        assert_eq!(span("costs $5 and $"), None, "a space before the closing dollar");
        assert_eq!(span("$ x$"), None, "a space after the opening dollar");
        assert_eq!(span("so $$"), None, "the opening of a display");
        assert_eq!(span("so $$x$"), None, "a display being typed");
        assert_eq!(span("a \\$5 b$"), None, "an escaped dollar opens nothing");
    }
}

/// When the `}` just typed at `ch` closes `\ref{label}` or `\eqref{label}` in paragraph `p`'s
/// plain text: its range (`start..ch`), the label and whether it is `\eqref`.
pub(crate) fn ref_span(p: &deckcraft_model::text::Paragraph, ch: usize) -> Option<(usize, usize, String, bool)> {
    let chars: Vec<char> = p.text().chars().take(ch).collect();
    if chars.len() != ch || chars.last() != Some(&'}') {
        return None;
    }
    let open = chars.iter().rposition(|c| *c == '{')?;
    let label: String = chars[open + 1..ch - 1].iter().collect();
    if label.trim().is_empty() || label.chars().any(|c| c.is_whitespace() || c == '\u{FFFC}' || c == '\u{b}') {
        return None;
    }
    let head: String = chars[..open].iter().collect();
    let (start, paren) = if head.ends_with("\\eqref") {
        (open - "\\eqref".len(), true)
    } else if head.ends_with("\\ref") {
        (open - "\\ref".len(), false)
    } else {
        return None;
    };
    Some((start, ch, label, paren))
}

/// After a `}` is typed: turn the `\ref{…}` or `\eqref{…}` it closes into a reference. `true`
/// when it did.
pub(crate) fn ref_to_reference(s: &mut Session) -> Result<bool> {
    let Some(t) = s.doc()?.selection.text.clone() else { return Ok(false) };
    if t.anchor != t.caret {
        return Ok(false);
    }
    let found = {
        let st = s.doc()?;
        super::text::body_of(st, &t).and_then(|b| b.paragraphs.get(t.caret.0)).and_then(|p| ref_span(p, t.caret.1))
    };
    let Some((start, end, label, paren)) = found else { return Ok(false) };
    let para = t.caret.0;
    super::text::edit_text(s, move |body, t| {
        let at = ed::delete(body, (para, start), (para, end));
        let props = ed::props_at(body, at);
        let run = Run { text: label.clone(), props, kind: RunKind::Ref { label: label.clone(), paren } };
        let src = TextBody { paragraphs: vec![deckcraft_model::text::Paragraph { runs: vec![run], ..Default::default() }], ..Default::default() };
        let c = ed::insert_body(body, at, &src);
        t.anchor = c;
        t.caret = c;
    })?;
    Ok(true)
}

/// When the `}` just typed at `ch` closes `\cite{keys}`, `\citep{keys}` or `\citet{keys}` (an
/// optional `[note]` between is not taken) in paragraph `p`'s plain text: its range, the keys and
/// whether it is `\citet` (in the sentence).
pub(crate) fn cite_span(p: &deckcraft_model::text::Paragraph, ch: usize) -> Option<(usize, usize, Vec<String>, bool)> {
    let chars: Vec<char> = p.text().chars().take(ch).collect();
    if chars.len() != ch || chars.last() != Some(&'}') {
        return None;
    }
    let open = chars.iter().rposition(|c| *c == '{')?;
    let inner: String = chars[open + 1..ch - 1].iter().collect();
    if inner.chars().any(|c| c == '\u{FFFC}' || c == '\u{b}' || c == '{') {
        return None;
    }
    let keys: Vec<String> = inner.split(',').map(|k| k.trim().to_owned()).filter(|k| !k.is_empty()).collect();
    if keys.is_empty() || keys.iter().any(|k| k.chars().any(char::is_whitespace)) {
        return None;
    }
    let head: String = chars[..open].iter().collect();
    let (start, textual) = if head.ends_with("\\citet") {
        (open - "\\citet".len(), true)
    } else if head.ends_with("\\citep") {
        (open - "\\citep".len(), false)
    } else if head.ends_with("\\cite") {
        (open - "\\cite".len(), false)
    } else {
        return None;
    };
    Some((start, ch, keys, textual))
}

/// After a `}` is typed: turn the `\cite{…}`, `\citep{…}` or `\citet{…}` it closes into a
/// citation, keeping a copy of its entries. `true` when it did.
pub(crate) fn cite_to_citation(s: &mut Session) -> Result<bool> {
    let Some(t) = s.doc()?.selection.text.clone() else { return Ok(false) };
    if t.anchor != t.caret {
        return Ok(false);
    }
    let found = {
        let st = s.doc()?;
        super::text::body_of(st, &t).and_then(|b| b.paragraphs.get(t.caret.0)).and_then(|p| cite_span(p, t.caret.1))
    };
    let Some((start, end, keys, textual)) = found else { return Ok(false) };
    super::cite::keep_entries(s, &keys)?;
    let para = t.caret.0;
    super::text::edit_text(s, move |body, t| {
        let at = ed::delete(body, (para, start), (para, end));
        let props = ed::props_at(body, at);
        let c = ed::insert_body(body, at, &super::cite::cite_run(keys, textual, props));
        t.anchor = c;
        t.caret = c;
    })?;
    Ok(true)
}

#[cfg(test)]
mod ref_tests {
    use super::ref_span;
    use deckcraft_model::text::{Paragraph, Run};

    fn span(s: &str) -> Option<(usize, usize, String, bool)> {
        let p = Paragraph { runs: vec![Run::new(s)], ..Default::default() };
        ref_span(&p, s.chars().count())
    }

    #[test]
    fn typed_references_are_recognised() {
        assert_eq!(span("by \\eqref{eq:lyap}"), Some((3, 18, "eq:lyap".into(), true)));
        assert_eq!(span("see \\ref{a}"), Some((4, 11, "a".into(), false)));
        assert_eq!(span("\\textbf{a}"), None);
        assert_eq!(span("\\ref{}"), None);
    }
}
