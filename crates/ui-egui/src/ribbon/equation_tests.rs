//! The Equation tab with the equation editor open.

use deckcraft_model::text::RunKind;
use serde_json::json;

use crate::{Services, SlideApp};

fn latex_of_equations(app: &SlideApp) -> Vec<String> {
    let Ok(doc) = app.session.doc() else { return vec![] };
    doc.doc
        .slides
        .iter()
        .flat_map(|s| s.shapes.iter())
        .flat_map(|sh| sh.text.iter())
        .flat_map(|t| t.paragraphs.iter())
        .flat_map(|p| p.runs.iter())
        .filter_map(|r| match &r.kind {
            RunKind::Equation { latex, .. } => Some(latex.clone()),
            _ => None,
        })
        .collect()
}

fn editor_latex(h: &egui_kittest::Harness<'_, SlideApp>) -> Option<String> {
    let dialogs = crate::control::inspect(h.state(), &h.ctx)["dialogs"].as_array().cloned().unwrap_or_default();
    dialogs.iter().find(|d| d["key"] == "equation").and_then(|d| d["fields"]["latex"].as_str().map(str::to_owned))
}

/// A structure picked on the tab goes in at the editor's caret, the next pick lands in its first
/// empty place, Done applies it, and the tab shown before comes back.
#[test]
fn structures_go_in_at_the_editor_caret() {
    let session = deckcraft_engine::Session::with_new();
    let mut h = crate::test_harness::harness(session, Services::default());
    h.state_mut().ui.tab = "Insert".into();
    h.state_mut().run("text.insertEquation", json!({})).unwrap();
    h.run_steps(4);
    assert!(h.state().dialogs.equation_open, "the editor opened");
    assert_eq!(h.state().ui.tab, super::EQUATION_TAB, "the editor brings its tab forward");

    let ctx = h.ctx.clone();
    crate::dialogs::insert_forms::equation::insert(&ctx, r"\frac{#}{#}");
    h.run_steps(2);
    crate::dialogs::insert_forms::equation::insert(&ctx, "x");
    h.run_steps(2);
    assert_eq!(editor_latex(&h).as_deref(), Some(r"\frac{x}{}"), "the second pick fills the first empty place");

    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    h.run_steps(4);
    assert!(!h.state().dialogs.equation_open, "Done closed the editor");
    assert!(latex_of_equations(h.state()).iter().any(|l| l == r"\frac{x}{}"), "the equation holds what was picked");
    assert_eq!(h.state().ui.tab, "Insert", "the tab shown before the editor comes back");
}
