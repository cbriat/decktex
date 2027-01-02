use super::{Icon, SlideApp, json};
use craft::keymap::CommandRef;
use craft::menu::ribbon::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button, SplitButton, SplitMenu, ToggleButton};
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, PopupKind, Props as _, Show as _, ShowContainer as _, TooltipSpec, Trigger};
use craft::ui::controls::disclosure::DisclosureGlyph;
use craft::ui::display::Divider;
use craft::ui::layout_components::Stack;
use craft::ui::menu::{Menu, MenuItem};
use egui::Ui;

/// Opens the slide show's start, setup, rehearsal and playback controls.
pub(crate) fn slide_show(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    row.group(RibbonGroup::new("slideShow.start", "Start", Icon::PlayFromStart.id().into()), |ui| {
        Button::command("show.start")
            .icon(Icon::PlayFromStart.id())
            .label(crate::i18n::t_flat("Play from Start"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
        Button::command("show.fromCurrent")
            .icon(Icon::PlayFromCurrent.id())
            .label(crate::i18n::t_flat("Play from Current Slide"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
        if !app.presenter_disabled {
            ToggleButton::command("show.presenter")
                .icon(Icon::PresenterView.id())
                .label(tl!("Presenter View"))
                .arrangement(Arrangement::Stacked)
                .show(ui);
        }
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "customShow"})))
            .icon(Icon::CustomShow.id())
            .label(crate::i18n::t_flat("Custom Show"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
    row.group(RibbonGroup::new("slideShow.setup", "Set Up", Icon::SetUpShow.id().into()), |ui| {
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "setupShow"})))
            .icon(Icon::SetUpShow.id())
            .label(tl!("Set Up Slide Show"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
        ToggleButton::command("slide.hide").icon(Icon::HideSlide.id()).label(tl!("Hide Slide")).arrangement(Arrangement::Stacked).show(ui);
        ToggleButton::command("slide.detail").icon(Icon::IncreaseIndent.id()).label(tl!("Detail Slide")).arrangement(Arrangement::Stacked).show(ui);
    });
    row.group(RibbonGroup::new("slideShow.rehearse", "Rehearse", Icon::RehearseTimings.id().into()), |ui| {
        Button::command(CommandRef::with_params("show.start", json!({"rehearse": true})))
            .icon(Icon::RehearseTimings.id())
            .label(crate::i18n::t_flat("Rehearse Timings"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
        if app.services.microphone.is_some() {
            SplitButton::<()>::command(
                CommandRef::with_params("show.start", json!({"record": true})),
                SplitMenu::Body(Box::new(|ui, _| narration_menu(app, ui, true))),
            )
            .label(tl!("Record"))
            .icon(Icon::Record.id())
            .arrangement(Arrangement::Stacked)
            .show(ui);
        } else {
            no_microphone(ui);
        }
    });
    row.group(RibbonGroup::new("slideShow.options", "Show Options", Icon::SetUpShow.id().into()), |ui| {
        Stack::new().show(ui, |ui, _| {
            let timings = app.session.active().is_none_or(|d| d.doc.show.use_timings);
            let output = Checkbox::new(Bind::given(timings)).label(tl!("Use Timings")).show(ui);
            if let Some(value) = output.events.committed() {
                let _ = app.run("show.setup", json!({"useTimings": value}));
            }
            let narration = app.session.active().is_none_or(|d| !d.doc.show.without_narration);
            let output = Checkbox::new(Bind::given(narration)).label(tl!("Play Narrations")).show(ui);
            if let Some(value) = output.events.committed() {
                let _ = app.run("show.setup", json!({"noNarration": !value}));
            }
            let media = app.session.active().is_none_or(|d| d.doc.show.show_media_controls);
            let output = Checkbox::new(Bind::given(media)).label(tl!("Show Media Controls")).show(ui);
            if let Some(value) = output.events.committed() {
                let _ = app.run("show.setup", json!({"showMediaControls": value}));
            }
        });
    });
}

/// The Record button where no microphone can be reached (the web): disabled, saying why.
fn no_microphone(ui: &mut Ui) {
    Button::new(tl!("Record"))
        .icon(Icon::Record.id())
        .arrangement(Arrangement::Stacked)
        .enabled(false)
        .tooltip(TooltipSpec::new(tl!("Record")).disabled_text(tl!("Recording narration needs a microphone, and none can be reached here")))
        .show(ui);
}

/// Recording narration: where to start (`starts`), the microphone to record from, and clearing
/// what was recorded.
fn narration_menu(app: &mut SlideApp, ui: &mut Ui, starts: bool) {
    let current = app.session.active().map_or(0, |d| d.selection.slide);
    if starts {
        MenuItem::command(CommandRef::with_params("show.start", json!({"record": true}))).label(tl!("Record from Beginning")).show(ui);
        MenuItem::command(CommandRef::with_params("show.start", json!({"record": true, "from": current})))
            .label(tl!("Record from Current Slide"))
            .show(ui);
        Divider::horizontal().show(ui);
    }
    MenuItem::heading(tl!("Microphone")).show(ui);
    let chosen = app.ui.narration_device.clone();
    let devices = app.services.microphone.as_mut().map(|m| m.devices()).unwrap_or_default();
    // The chosen device, or the default one while none is chosen or the chosen one is gone.
    let chosen_here = chosen.as_ref().filter(|c| devices.iter().any(|(n, _)| n == *c));
    for (name, default) in &devices {
        let on = chosen_here.map_or(*default, |c| c == name);
        let label = if *default { crate::i18n::fmt(tl!("{device} (system default)"), &[("device", name)]) } else { name.clone() };
        if MenuItem::new(label).check(on).show(ui).ran {
            let _ = app.run("narration.device", json!({"name": name}));
        }
    }
    if devices.is_empty() {
        MenuItem::new(tl!("No microphone found")).enabled(false).show(ui);
    }
    Divider::horizontal().show(ui);
    MenuItem::command(CommandRef::with_params("slide.clearNarration", json!({"indices": [current]})))
        .label(tl!("Clear Narration on Current Slide"))
        .show(ui);
    MenuItem::command(CommandRef::with_params("slide.clearNarration", json!({}))).label(tl!("Clear Narration on All Slides")).show(ui);
}

/// Opens narration recording and its help link.
pub(crate) fn record(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    row.group(RibbonGroup::new("record.start", "Start", Icon::Record.id().into()), |ui| {
        Button::new(tl!("Cameo"))
            .icon(Icon::Cameo.id())
            .arrangement(Arrangement::Stacked)
            .enabled(false)
            .tooltip(TooltipSpec::new(tl!("Cameo")).disabled_text(tl!("Camera capture is not available yet")))
            .show(ui);
        // With a microphone these record narration; without one they rehearse the timings.
        let mic = app.services.microphone.is_some();
        Button::command(CommandRef::with_params("show.start", json!({"rehearse": true, "record": mic})))
            .icon(Icon::PlayFromStart.id())
            .label(crate::i18n::t_flat("From Beginning"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
        let from = app.session.active().map_or(0, |d| d.selection.slide);
        Button::command(CommandRef::with_params("show.start", json!({"from": from, "rehearse": true, "record": mic})))
            .icon(Icon::PlayFromCurrent.id())
            .label(crate::i18n::t_flat("From Current Slide"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
        if mic {
            let button = Button::new(tl!("Microphone"))
                .icon(Icon::Audio.id())
                .arrangement(Arrangement::Stacked)
                .trailing_icon(DisclosureGlyph::menu_button())
                .popup(PopupKind::Menu)
                .show(ui);
            Menu::new(tl!("Microphone")).opened_by(&button.response, Trigger::Click).show(ui, |ui, _| narration_menu(app, ui, false));
        }
    });
    row.group(RibbonGroup::new("record.help", "Learn More", Icon::Help.id().into()), |ui| {
        if Button::new(crate::i18n::t_flat("Learn More")).icon(Icon::Help.id()).arrangement(Arrangement::Stacked).show(ui).clicked() {
            app.open_url(deckcraft_engine::links::APP_PAGE);
        }
    });
}
