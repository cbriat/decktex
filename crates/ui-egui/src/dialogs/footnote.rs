//! Footnote: the text of a new footnote at the caret, or of the one just before it.

use craft::ui::dialog::DialogHost;
use craft::ui::patterns::form_dialogs::{DialogFields, HostedParamDialog, Param, ParamDialog, ParamKind, ParamLayout, ParamResult};
use egui::Context;
use serde_json::{Value, json};

use super::SlideApp;

/// `params`: `text` (the footnote's, when editing) and `edit`.
pub(crate) fn open(_app: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
    let text = params["text"].as_str().unwrap_or("").to_owned();
    let editing = params["edit"].as_bool().unwrap_or(false);
    let fields = DialogFields::from_pairs([("text", text.clone()), ("edit", if editing { "1" } else { "" }.to_owned())]);
    HostedParamDialog::new(ctx, "footnote", fields, move |fields| {
        let params = vec![
            Param::new("text", tl!("Text (LaTeX, as in \\footnote{…})"), ParamKind::text(&text)).multiline(3).full_width(),
            Param::read_only_text("note", "", tl!("It shows at the foot of the slide, numbered in reading order; empty removes it.")).full_width(),
        ];
        let title = if editing { tl!("Edit Footnote") } else { tl!("Footnote") };
        ParamDialog::new("footnote", title, params).layout(ParamLayout::Document).values(craft::ui::contract::Bind::bound(fields))
    })
}

/// Inserts the footnote, or gives the edited one its text.
pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _host: &mut DialogHost) -> Result<(), String> {
    let text = result.fields.text("text").unwrap_or("").trim().to_owned();
    if result.fields.text("edit") == Some("1") {
        return app.run("footnote.edit", json!({"text": text})).map(|_| ());
    }
    if text.is_empty() {
        return Err(tl!("Type the footnote's text").to_owned());
    }
    app.run("footnote.insert", json!({"text": text})).map(|_| ())
}
