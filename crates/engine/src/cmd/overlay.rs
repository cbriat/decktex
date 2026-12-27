//! Overlays as beamer has them (`deckcraft_model::overlay`): a pause before a paragraph or a
//! shape, overlay specifications (`<2->`, `<1-3>`), and lists shown one item a step (`[<+->]`).
//! While text is edited they apply to the selected paragraphs; otherwise to the selected shapes.

use deckcraft_model::overlay::{self, Overlay};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, edit_shapes, has_slide, str_param};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "overlay.pause",
            "Pause Before",
            ["Animations", "Overlays"],
            None,
            "{on?: bool (default: the opposite of the first target's)} : a pause (beamer's \\pause) before the selected paragraphs while text is edited, else before the selected shapes: they, and what follows on the slide, show one click later",
            has_slide,
            pause
        ),
        cmd!(
            "overlay.set",
            "Overlay Steps",
            ["Animations", "Overlays"],
            None,
            "{spec?: string (beamer overlay specification without the angle brackets: \"2-\", \"1-3\", \"3\", \"1,3-\", \"+-\"; empty clears), only?: bool (while hidden it takes no room, as \\only; else it keeps its room, as \\uncover)} : the steps the selected paragraphs (while text is edited) or shapes show on",
            has_slide,
            set
        ),
        cmd!(
            "overlay.alert",
            "Alert Steps",
            ["Animations", "Overlays"],
            None,
            "{spec: string (steps, as beamer's \\alert<2>{…}: \"2\", \"2-\", \"1,3\"; empty clears)} : the steps the selected paragraphs (while text is edited) or shapes show in the alert colour on",
            has_slide,
            alert
        ),
        cmd!(
            "overlay.stepByStep",
            "One Item a Step",
            ["Animations", "Overlays"],
            None,
            "{on?: bool, spec?: string (each item's specification, default \"+-\")} : the list items of the selected text shapes (or of the text being edited) show one a step, as beamer's \\begin{itemize}[<+->]",
            has_slide,
            step_by_step
        ),
        cmd!(
            "overlay.clear",
            "Clear Overlays",
            ["Animations", "Overlays"],
            None,
            "{all?: bool (every shape and paragraph of the slide)} : removes pauses and overlay specifications from the selection (its shapes and all their paragraphs)",
            has_slide,
            clear
        ),
        cmd!(
            query "overlay.state",
            "Overlays",
            [],
            None,
            "{} → {target: paragraph|shape|none, pause, spec, alert, stepByStep, steps (of the slide), clicks (the slide show plays)}",
            has_slide,
            state
        ),
    ]
}

/// What the overlay commands change: the selected paragraphs of the text being edited, or shapes.
enum Target {
    Paragraphs,
    Shapes,
}

fn target(s: &Session, cmd: &str) -> Result<Target> {
    let doc = s.doc()?;
    match &doc.selection.text {
        Some(t) if t.notes || t.cell.is_some() => Err(bad(cmd, "overlays apply to the paragraphs of a shape's text, not to notes or table cells")),
        Some(_) => Ok(Target::Paragraphs),
        None if doc.selection.shapes.is_empty() => Err(bad(cmd, "select shapes or put the caret in a paragraph")),
        None => Ok(Target::Shapes),
    }
}

/// `mark` with `f` applied, `None` once nothing is left of it.
fn apply(mark: &mut Option<Overlay>, f: impl FnOnce(&mut Overlay)) {
    let mut o = mark.take().unwrap_or_default();
    f(&mut o);
    *mark = (!o.is_empty()).then_some(o);
}

/// Runs `f` on the overlay mark of each target: the selected paragraphs, or the selected shapes.
/// `first` gets the first target's mark, read before any change.
fn edit_marks(s: &mut Session, p: &Value, cmd: &str, f: impl Fn(&mut Option<Overlay>, &Option<Overlay>)) -> Result<Value> {
    match target(s, cmd)? {
        Target::Paragraphs => {
            let n = super::text::edit_text(s, move |body, t| {
                let (a, b) = t.ordered();
                let first = body.paragraphs.get(a.0).and_then(|p| p.overlay.clone());
                let mut n = 0;
                for para in body.paragraphs.iter_mut().take(b.0 + 1).skip(a.0) {
                    f(&mut para.overlay, &first);
                    n += 1;
                }
                n
            })?;
            Ok(json!({"paragraphs": n}))
        }
        Target::Shapes => {
            let first = {
                let doc = s.doc()?;
                doc.selected_shapes().first().and_then(|sh| sh.overlay.clone())
            };
            let n = edit_shapes(s, p, cmd, |sh| {
                f(&mut sh.overlay, &first);
                Ok(())
            })?;
            Ok(json!({"shapes": n}))
        }
    }
}

fn pause(s: &mut Session, p: &Value) -> Result<Value> {
    let on = p.get("on").and_then(Value::as_bool);
    edit_marks(s, p, "overlay.pause", move |mark, first| {
        let on = on.unwrap_or_else(|| !first.as_ref().is_some_and(|o| o.pause));
        apply(mark, |o| o.pause = on);
    })
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "overlay.set";
    let spec = str_param(p, "spec");
    let only = p.get("only").and_then(Value::as_bool);
    if spec.is_none() && only.is_none() {
        return Err(bad(cmd, "give spec (\"\" clears) or only"));
    }
    if let Some(spec) = spec {
        overlay::check(spec).map_err(|e| bad(cmd, e))?;
    }
    let spec = spec.map(|s| s.trim().trim_start_matches('<').trim_end_matches('>').trim().to_owned());
    edit_marks(s, p, cmd, move |mark, _| {
        apply(mark, |o| {
            if let Some(spec) = &spec {
                o.spec.clone_from(spec);
            }
            if let Some(only) = only {
                o.only = only;
            }
        });
    })
}

fn alert(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "overlay.alert";
    let spec = str_param(p, "spec").ok_or_else(|| bad(cmd, "spec is required (\"\" clears)"))?;
    overlay::check(spec).map_err(|e| bad(cmd, e))?;
    let spec = spec.trim().trim_start_matches('<').trim_end_matches('>').trim().to_owned();
    edit_marks(s, p, cmd, move |mark, _| apply(mark, |o| o.alert.clone_from(&spec)))
}

fn step_by_step(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "overlay.stepByStep";
    let spec = str_param(p, "spec").unwrap_or("+-").trim().trim_start_matches('<').trim_end_matches('>').trim().to_owned();
    overlay::check(&spec).map_err(|e| bad(cmd, e))?;
    let on = p.get("on").and_then(Value::as_bool);
    // The list is the shape's text: while text is edited, the shape being edited.
    let editing = s.doc()?.selection.text.as_ref().filter(|t| !t.notes && t.cell.is_none()).map(|t| t.shape);
    let first = {
        let doc = s.doc()?;
        let shapes = doc.selected_shapes();
        let shape = match editing {
            Some(id) => doc.doc.slides.get(doc.selection.slide).and_then(|sl| deckcraft_model::find_shape(&sl.shapes, id)),
            None => shapes.first().copied(),
        };
        shape.and_then(|sh| sh.overlay.clone())
    };
    let on = on.unwrap_or_else(|| first.as_ref().is_none_or(|o| o.items.is_empty()));
    let params = match editing {
        Some(id) => json!({"ids": [id.0]}),
        None => p.clone(),
    };
    let n = edit_shapes(s, &params, cmd, |sh| {
        if sh.text.is_none() {
            return Ok(());
        }
        apply(&mut sh.overlay, |o| o.items = if on { spec.clone() } else { String::new() });
        Ok(())
    })?;
    Ok(json!({"shapes": n, "on": on}))
}

fn clear(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "overlay.clear";
    let all = p.get("all").and_then(Value::as_bool).unwrap_or(false);
    let clear_shape = |sh: &mut deckcraft_model::Shape| {
        sh.overlay = None;
        if let Some(t) = sh.text.as_mut() {
            for para in &mut t.paragraphs {
                para.overlay = None;
            }
        }
    };
    if all {
        let slide = s.doc()?.selection.slide;
        s.edit(|doc, _| {
            let sl = doc.slides.get_mut(slide).ok_or_else(|| bad(cmd, "no slide"))?;
            std::sync::Arc::make_mut(sl).shapes.iter_mut().for_each(clear_shape);
            Ok(())
        })?;
        return Ok(json!({"slide": slide}));
    }
    match target(s, cmd)? {
        Target::Paragraphs => edit_marks(s, p, cmd, |mark, _| *mark = None),
        Target::Shapes => {
            let n = edit_shapes(s, p, cmd, |sh| {
                clear_shape(sh);
                Ok(())
            })?;
            Ok(json!({"shapes": n}))
        }
    }
}

/// A beamer overlay command typed at the start of a paragraph, then a space: `\only<2>`,
/// `\visible<2->`, `\uncover<…>`, `\onslide<…>` or `\alert<…>`, with the length of its text
/// (the space included) and what it sets.
fn typed_command(para_text: &str) -> Option<(usize, Box<dyn FnOnce(&mut Overlay)>)> {
    let rest = para_text.strip_prefix('\\')?;
    let name: String = rest.chars().take_while(char::is_ascii_alphabetic).collect();
    let after = rest.get(name.len()..)?.strip_prefix('<')?;
    let close = after.find('>')?;
    let spec = after.get(..close)?.trim().to_owned();
    if !after.get(close + 1..)?.starts_with(' ') || overlay::check(&spec).is_err() {
        return None;
    }
    // `\`, the name, `<`, the specification, `>` and the space.
    let len = 1 + name.chars().count() + 1 + after.get(..close)?.chars().count() + 2;
    let set: Box<dyn FnOnce(&mut Overlay)> = match name.as_str() {
        "only" => Box::new(move |o| {
            o.spec = spec;
            o.only = true;
        }),
        "visible" | "uncover" | "onslide" => Box::new(move |o| {
            o.spec = spec;
            o.only = false;
        }),
        "alert" => Box::new(move |o| o.alert = spec),
        _ => return None,
    };
    Some((len, set))
}

/// Typing beamer's overlay commands sets a paragraph's overlay. `\pause` alone in its paragraph
/// then Enter, or `\pause` and a space at the start of a paragraph, becomes a pause before that
/// paragraph; `\only<2>`, `\visible<2->`, `\uncover<…>`, `\onslide<…>` or `\alert<…>` and a
/// space at its start, its steps (taking no room while hidden for `\only`) or its alert steps. The
/// command's text goes. Call with the typed `text` before inserting a newline (`before`) and after
/// inserting a space; `true` when it set an overlay (and, before, the newline is not to be typed).
pub(crate) fn typed_pause(s: &mut Session, text: &str, before: bool) -> Result<bool> {
    const PAUSE: &str = "\\pause";
    let Some(t) = s.doc()?.selection.text.clone() else { return Ok(false) };
    if t.notes || t.cell.is_some() || t.is_range() {
        return Ok(false);
    }
    let para_text = {
        let doc = s.doc()?;
        let Some(sh) = doc.doc.slides.get(doc.selection.slide).and_then(|sl| deckcraft_model::find_shape(&sl.shapes, t.shape)) else {
            return Ok(false);
        };
        sh.text.as_ref().and_then(|b| b.paragraphs.get(t.caret.0)).map(deckcraft_model::text::Paragraph::text).unwrap_or_default()
    };
    let n = PAUSE.chars().count();
    let (cut, set): (usize, Box<dyn FnOnce(&mut Overlay)>) = match (before, text) {
        // The paragraph is just `\pause`, the caret at its end.
        (true, "\n") if para_text.trim() == PAUSE && t.caret.1 == para_text.chars().count() => {
            (para_text.chars().count(), Box::new(|o: &mut Overlay| o.pause = true))
        }
        // `\pause ` typed at the start: the space just went in after it.
        (false, " ") if para_text.starts_with("\\pause ") && t.caret.1 == n + 1 => (n + 1, Box::new(|o: &mut Overlay| o.pause = true)),
        // `\only<2> ` and the others: the space just went in after the `>`.
        (false, " ") => match typed_command(&para_text) {
            Some((len, set)) if t.caret.1 == len => (len, set),
            _ => return Ok(false),
        },
        _ => return Ok(false),
    };
    super::text::edit_text(s, move |body, sel| {
        let at = deckcraft_model::edit::delete(body, (sel.caret.0, 0), (sel.caret.0, cut));
        if let Some(p) = body.paragraphs.get_mut(at.0) {
            apply(&mut p.overlay, set);
        }
        sel.anchor = at;
        sel.caret = at;
    })?;
    Ok(true)
}

fn state(s: &mut Session, _p: &Value) -> Result<Value> {
    let doc = s.doc()?;
    let slide = doc.doc.slides.get(doc.selection.slide).ok_or_else(|| bad("overlay.state", "no slide"))?;
    let plan = overlay::plan(slide);
    let clicks = overlay::overlay_animations(slide).iter().filter(|a| a.start == deckcraft_model::anim::AnimStart::OnClick).count();
    let (target, mark, items) = match &doc.selection.text {
        Some(t) if !t.notes && t.cell.is_none() => {
            let shape = deckcraft_model::find_shape(&slide.shapes, t.shape);
            let para = shape.and_then(|sh| sh.text.as_ref()).and_then(|b| b.paragraphs.get(t.ordered().0.0));
            ("paragraph", para.and_then(|p| p.overlay.clone()), shape.and_then(|sh| sh.overlay.clone()).map(|o| o.items))
        }
        Some(_) => ("none", None, None),
        None => match doc.selected_shapes().first() {
            Some(sh) => ("shape", sh.overlay.clone(), sh.overlay.clone().map(|o| o.items)),
            None => ("none", None, None),
        },
    };
    let mark = mark.unwrap_or_default();
    Ok(json!({
        "target": target,
        "pause": mark.pause,
        "spec": mark.spec,
        "alert": mark.alert,
        "only": mark.only,
        "stepByStep": items.is_some_and(|i| !i.is_empty()),
        "steps": plan.steps,
        "clicks": clicks,
    }))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn shown_paragraphs(s: &Session, step: usize) -> Vec<String> {
        let doc = &s.doc().unwrap().doc;
        let slide = &doc.slides[0];
        let tl = deckcraft_anim::Timeline::for_show(slide, doc.slide_size.width, doc.slide_size.height);
        let mut out = Vec::new();
        for sh in &slide.shapes {
            if !tl.state(sh.id, None, step, 0.0).visible {
                continue;
            }
            for (i, p) in sh.text.iter().flat_map(|t| t.paragraphs.iter().enumerate()) {
                if tl.state(sh.id, Some(i), step, 0.0).visible {
                    out.push(p.runs.iter().map(|r| r.text.as_str()).collect());
                }
            }
        }
        out
    }

    fn deck_with_list() -> Session {
        let mut s = Session::with_new();
        s.execute("insert.textBox", &json!({})).unwrap();
        s.execute("text.insert", &json!({"text": "one\ntwo\nthree"})).unwrap();
        s
    }

    #[test]
    fn a_pause_on_a_paragraph_holds_it_and_the_rest_for_a_click() {
        let mut s = deck_with_list();
        s.execute("text.select", &json!({"anchor": [1, 0], "caret": [1, 0]})).unwrap();
        s.execute("overlay.pause", &json!({})).unwrap();
        assert_eq!(shown_paragraphs(&s, 0), vec!["one"]);
        assert_eq!(shown_paragraphs(&s, 1), vec!["one", "two", "three"]);
        // Typed after the pause, a new paragraph waits with the others.
        s.execute("text.select", &json!({"anchor": [2, 5], "caret": [2, 5]})).unwrap();
        s.execute("text.insert", &json!({"text": "\nfour"})).unwrap();
        assert!(!shown_paragraphs(&s, 0).contains(&"four".to_owned()));
    }

    #[test]
    fn one_item_a_step_takes_a_click_per_item() {
        let mut s = deck_with_list();
        s.execute("overlay.stepByStep", &json!({})).unwrap();
        let state = s.execute("overlay.state", &json!({})).unwrap();
        assert_eq!(state["clicks"], 2);
        assert_eq!(shown_paragraphs(&s, 0).len(), 1);
        assert_eq!(shown_paragraphs(&s, 2).len(), 3);
    }

    #[test]
    fn typing_pause_makes_a_pause() {
        let mut s = deck_with_list();
        // `\pause` alone on a line, then Enter: the line becomes the pause, not text.
        s.execute("text.select", &json!({"anchor": [0, 3], "caret": [0, 3]})).unwrap();
        s.execute("text.insert", &json!({"text": "\n"})).unwrap();
        s.execute("text.insert", &json!({"text": "\\pause"})).unwrap();
        s.execute("text.insert", &json!({"text": "\n"})).unwrap();
        let state = s.execute("overlay.state", &json!({})).unwrap();
        assert_eq!(state["pause"], true);
        assert_eq!(shown_paragraphs(&s, 0), vec!["one"]);
        assert!(!shown_paragraphs(&s, 1).iter().any(|p| p.contains("pause")), "the command's text is gone");
        // At the start of a line, `\pause ` and the text after it.
        let mut s = deck_with_list();
        s.execute("text.select", &json!({"anchor": [2, 0], "caret": [2, 0]})).unwrap();
        for c in ["\\", "p", "a", "u", "s", "e", " "] {
            s.execute("text.insert", &json!({"text": c})).unwrap();
        }
        assert_eq!(shown_paragraphs(&s, 0), vec!["one", "two"]);
        assert_eq!(shown_paragraphs(&s, 1), vec!["one", "two", "three"], "the command's text is gone");
    }

    #[test]
    fn typing_only_visible_and_alert_sets_the_paragraph_steps() {
        let typed = |at: usize, command: &str| {
            let mut s = deck_with_list();
            s.execute("text.select", &json!({"anchor": [at, 0], "caret": [at, 0]})).unwrap();
            for c in command.chars() {
                s.execute("text.insert", &json!({"text": c.to_string()})).unwrap();
            }
            let state = s.execute("overlay.state", &json!({})).unwrap();
            (s, state)
        };
        // `\only<2> `: shown from step 2 and taking no room before it; the command's text goes.
        let (s, state) = typed(1, "\\only<2> ");
        assert_eq!((state["spec"].as_str(), state["only"].as_bool()), (Some("2"), Some(true)), "{state}");
        assert_eq!(shown_paragraphs(&s, 0), vec!["one", "three"]);
        assert!(shown_paragraphs(&s, 1).contains(&"two".to_owned()), "the command's text is gone");
        // `\visible<2-> ` keeps its room while hidden.
        let (_, state) = typed(2, "\\visible<2-> ");
        assert_eq!((state["spec"].as_str(), state["only"].as_bool()), (Some("2-"), Some(false)), "{state}");
        // `\alert<3> ` sets the alert steps.
        let (_, state) = typed(0, "\\alert<3> ");
        assert_eq!(state["alert"], "3");
        // A specification beamer would refuse stays text.
        let (s, state) = typed(1, "\\only<x> ");
        assert!(state["spec"].as_str().is_none_or(str::is_empty));
        assert!(shown_paragraphs(&s, 0).iter().any(|p| p.starts_with("\\only<x> ")));
    }

    #[test]
    fn an_alert_colours_its_paragraph_on_its_steps_only() {
        let mut s = deck_with_list();
        s.execute("text.select", &json!({"anchor": [1, 0], "caret": [1, 0]})).unwrap();
        s.execute("overlay.alert", &json!({"spec": "2"})).unwrap();
        let doc = &s.doc().unwrap().doc;
        let slide = &doc.slides[0];
        let tl = deckcraft_anim::Timeline::for_show(slide, doc.slide_size.width, doc.slide_size.height);
        let id = slide
            .shapes
            .iter()
            .find(|sh| sh.text.as_ref().is_some_and(|t| t.paragraphs.iter().any(|p| p.overlay.is_some())))
            .map(|sh| sh.id)
            .unwrap();
        assert_eq!(tl.steps(), 1, "one click to alert");
        assert!(tl.state(id, Some(1), 0, 0.0).ink.is_none(), "not yet");
        assert!(tl.state(id, Some(1), 1, 0.0).ink.is_some(), "alerted on step 2");
        assert!(tl.state(id, Some(0), 1, 0.0).ink.is_none(), "only its paragraph");
        assert!(tl.paragraph_targets(id).contains(&1));
    }

    #[test]
    fn only_paragraphs_collapse_while_hidden() {
        let mut s = deck_with_list();
        s.execute("text.select", &json!({"anchor": [0, 0], "caret": [0, 0]})).unwrap();
        s.execute("overlay.set", &json!({"spec": "1", "only": true})).unwrap();
        s.execute("text.select", &json!({"anchor": [1, 0], "caret": [1, 0]})).unwrap();
        s.execute("overlay.set", &json!({"spec": "2"})).unwrap();
        let doc = &s.doc().unwrap().doc;
        let slide = &doc.slides[0];
        let tl = deckcraft_anim::Timeline::for_show(slide, doc.slide_size.width, doc.slide_size.height);
        let id = slide
            .shapes
            .iter()
            .find(|sh| sh.text.as_ref().is_some_and(|t| t.paragraphs.iter().any(|p| p.overlay.is_some())))
            .map(|sh| sh.id)
            .unwrap();
        assert!(!tl.state(id, Some(0), 0, 0.0).collapse, "shown on step 1");
        assert!(tl.state(id, Some(0), 1, 0.0).collapse, "hidden on step 2 and taking no room");
        assert!(!tl.state(id, Some(1), 0, 0.0).collapse, "an uncovered paragraph keeps its room");
    }

    #[test]
    fn a_bad_specification_is_refused_and_changes_nothing() {
        let mut s = deck_with_list();
        assert!(s.execute("overlay.set", &json!({"spec": "0-"})).is_err());
        assert_eq!(s.execute("overlay.state", &json!({})).unwrap()["spec"], "");
        s.execute("overlay.set", &json!({"spec": "<2->"})).unwrap();
        assert_eq!(s.execute("overlay.state", &json!({})).unwrap()["spec"], "2-");
    }
}
