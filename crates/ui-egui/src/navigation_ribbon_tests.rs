//! Section navigation (Design ▸ Navigation) and deck fields (Insert ▸ Deck Field) are reached from
//! the ribbon, not only from the command palette.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_engine::Session;
use deckcraft_model::nav::{self, Nav};
use deckcraft_model::text::RunKind;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::{Services, SlideApp};

fn harness(tab: &str) -> Harness<'static, SlideApp> {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "titleAndContent", "title": "Motivation"})).unwrap();
    let mut h = crate::test_harness::harness_with(s, Services::default(), Harness::builder().with_size(egui::vec2(3200.0, 900.0)), |_| {});
    h.state_mut().ui.tab = tab.into();
    h.run_steps(3);
    h
}

/// Opens the menu button `button` (a group may share its name) and picks `item`.
fn pick(h: &mut Harness<'static, SlideApp>, button: &str, item: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, button).click();
    h.run_steps(3);
    h.get_by_label(item).click();
    h.run_steps(3);
}

#[test]
fn the_design_tab_puts_a_section_bar_on_the_master() {
    let mut h = harness("Design");
    pick(&mut h, "Navigation", "Section Bar");
    let doc = &h.state().session.active().unwrap().doc;
    assert!(doc.masters[0].shapes.iter().any(|s| nav::kind(s) == Some(Nav::Row)), "a section bar on the master");
}

#[test]
fn the_insert_tab_adds_the_talks_title_as_a_deck_field() {
    let mut h = harness("Insert");
    pick(&mut h, "Deck Field", "Talk Title");
    let doc = &h.state().session.active().unwrap().doc;
    let fields: Vec<&str> = doc
        .slides
        .iter()
        .flat_map(|s| &s.shapes)
        .filter_map(|sh| sh.text.as_ref())
        .flat_map(|t| t.paragraphs.iter().flat_map(|p| &p.runs))
        .filter_map(|r| if let RunKind::Field { field } = &r.kind { Some(field.as_str()) } else { None })
        .collect();
    assert!(fields.contains(&"decktex.title"), "{fields:?}");
}
