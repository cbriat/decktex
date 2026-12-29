//! Code: a new code box, or the options of the selected one: its language, its code and the lines
//! highlighted step by step.

use craft::ui::contract::Bind;
use craft::ui::dialog::DialogHost;
use craft::ui::patterns::form_dialogs::{DialogFields, HostedParamDialog, Param, ParamDialog, ParamKind, ParamLayout, ParamResult};
use craft::ui::runtime::env::Label;
use deckcraft_engine::cmd::code;
use deckcraft_model::overlay::CODE_STEPS_TAG;
use egui::Context;
use serde_json::{Value, json};

use super::SlideApp;

/// `params`: `edit` for the selected code box's options, else a new box.
pub(crate) fn open(app: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
    let editing = params["edit"].as_bool().unwrap_or(false);
    let shape = editing.then(|| app.session.active().and_then(|st| st.selection.shapes.first().and_then(|id| st.shape(*id)).cloned())).flatten();
    let language = shape.as_ref().and_then(|sh| code::language_of(sh).map(str::to_owned)).unwrap_or_else(|| "python".to_owned());
    let steps = shape.as_ref().and_then(|sh| sh.tags.iter().find(|(k, _)| k == CODE_STEPS_TAG).map(|(_, v)| v.clone())).unwrap_or_default();
    let source = shape.as_ref().and_then(|sh| sh.text.as_ref()).map(code::source_of).unwrap_or_default();
    let numbered = shape.as_ref().is_some_and(|sh| code::first_number(sh).is_some());
    let fields = DialogFields::from_pairs([
        ("language", language.clone()),
        ("steps", steps.clone()),
        ("code", source.clone()),
        ("numbers", numbered.to_string()),
        ("edit", if editing { "1" } else { "" }.to_owned()),
    ]);
    HostedParamDialog::new(ctx, "code", fields, move |fields| {
        let languages: Vec<(String, Label)> = code::languages_list().map(|(key, name)| (key.to_owned(), Label::from(name))).collect();
        let params = vec![
            Param::new("language", tl!("Language:"), ParamKind::choice(languages, Some(language.clone()))),
            Param::new("code", tl!("Code"), ParamKind::text(&source)).multiline(8).full_width(),
            Param::new("numbers", tl!("Number the lines"), ParamKind::bool(numbered)),
            Param::new("steps", tl!("Highlight lines, step by step:"), ParamKind::text(&steps)),
            Param::read_only_text(
                "note",
                "",
                tl!("As in reveal.js: 1|3-5|8 highlights line 1 when the slide appears, lines 3 to 5 at the next click and line 8 at the one after; the other lines are dimmed. Leave empty for none."),
            )
            .full_width(),
        ];
        let title = if editing { tl!("Code Options") } else { tl!("Code") };
        ParamDialog::new("code", title, params).layout(ParamLayout::Document).values(Bind::bound(fields))
    })
}

/// Inserts the code box, or gives the selected one its new options.
pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _host: &mut DialogHost) -> Result<(), String> {
    let language = result.fields.text("language").unwrap_or("python").to_owned();
    let text = result.fields.text("code").unwrap_or("").trim_end().to_owned();
    let steps = result.fields.text("steps").unwrap_or("").trim().to_owned();
    let numbers = result.fields.bool("numbers").unwrap_or(false);
    let params = json!({"language": language, "text": text, "steps": steps, "lineNumbers": numbers});
    if result.fields.text("edit") == Some("1") {
        return app.run("code.set", params).map(|_| ());
    }
    app.run("insert.code", params).map(|_| ())
}
