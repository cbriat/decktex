//! JJ3: `show.presenter` answers the setting and where presenter view appears.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::json;

use crate::Services;
use crate::test_harness::{harness, harness_with};
use craft::behavior::{Monitor, MonitorKey};
use craft::window::system::FakeSystem;
use deckcraft_engine::Session;
use std::sync::Arc;

#[test]
fn show_presenter_answers_on_and_window() {
    let mut h = harness(Session::with_new(), Services::default());
    let app = h.state_mut();
    let v = app.run("show.presenter", json!({"on": true})).unwrap();
    assert_eq!(v, json!({"on": true, "window": true}));
    let v = app.run("show.presenter", json!({})).unwrap();
    assert_eq!(v["on"], false, "no `on` toggles: {v}");
}

#[test]
fn presenter_view_needs_a_second_display() {
    // One display: the presenter window covered the show (or the show covered it) and the
    // hidden window stalled every frame.
    let presenter = |displays: Option<usize>, setting: bool| {
        let system = Arc::new(FakeSystem::default());
        system.set_monitors(
            (0..displays.unwrap_or(0))
                .map(|i| Monitor::new(MonitorKey::new(format!("Display {i}"), [1280, 800]), [i as i32 * 1280, 0], [1280, 800], 1.0))
                .collect(),
        );
        let mut h = harness_with(
            Session::with_new(),
            Services::default(),
            egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)),
            move |platform| platform.install.window_system = system,
        );
        h.state_mut().ui.presenter_view = setting;
        h.state_mut().start_show(0, false);
        h.run_steps(3);
        h.state().show.as_ref().map(|s| s.presenter)
    };
    assert_eq!(presenter(Some(1), true), Some(false));
    assert_eq!(presenter(Some(2), true), Some(true));
    assert_eq!(presenter(None, true), Some(true), "a host that can't count displays keeps Presenter View");
    assert_eq!(presenter(Some(2), false), Some(false), "the setting still turns it off");
}

#[test]
fn with_two_displays_the_show_moves_to_the_other_one_and_the_screens_swap() {
    let system = Arc::new(FakeSystem::default());
    let laptop = Monitor::new(MonitorKey::new("Laptop", [1440, 900]), [0, 0], [1440, 900], 1.0);
    let projector = Monitor::new(MonitorKey::new("Projector", [1920, 1080]), [1440, 0], [1920, 1080], 1.0);
    system.set_monitors(vec![laptop, projector]);
    let mut h = harness_with(
        Session::with_new(),
        Services::default(),
        egui_kittest::Harness::builder().with_size(egui::vec2(1280.0, 800.0)),
        move |platform| platform.install.window_system = system,
    );
    h.state_mut().ui.presenter_view = true;
    h.state_mut().start_show(0, false);
    h.run_steps(2);
    let screens = h.state_mut().run("show.screens", json!({})).unwrap();
    assert_eq!(screens["audience"], "Projector", "the show goes to the other display: {screens}");
    assert_eq!(screens["presenter"], "Laptop", "Presenter View stays where the presenter works");
    let swapped = h.state_mut().run("show.screens", json!({"swap": true})).unwrap();
    assert_eq!((swapped["audience"].as_str(), swapped["presenter"].as_str()), (Some("Laptop"), Some("Projector")));
    assert_eq!(swapped["moving"], true, "the show leaves full screen to move");
    // One display: nothing to place or swap.
    let mut one = harness(Session::with_new(), Services::default());
    one.state_mut().start_show(0, false);
    one.run_steps(2);
    assert_eq!(one.state_mut().run("show.screens", json!({})).unwrap(), serde_json::Value::Null);
}
