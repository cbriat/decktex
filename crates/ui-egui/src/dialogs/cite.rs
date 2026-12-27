//! Citation: find entries of the deck's bibliography by key, author, title or year, and cite the
//! chosen ones at the caret (`cite.insert`).

use craft::behavior::{Selection, keyed};
use craft::ui::contract::{Bind, SelectMode, Show as _, ShowCollection as _};
use craft::ui::dialog::DialogHost;
use craft::ui::display::Text;
use craft::ui::list::{List, ListRow};
use craft::ui::patterns::form_dialogs::{DialogFields, HostedParamDialog, Param, ParamDialog, ParamKind, ParamLayout, ParamResult};
use egui::Context;
use serde_json::{Value, json};

use super::SlideApp;

/// Rows the list shows at most.
const SHOWN: usize = 200;

/// One entry the dialog offers: key, label ("[Aoki et al., 2019]"), title, and what a search
/// looks in (lower case).
#[derive(Clone)]
struct Row {
    key: String,
    label: String,
    title: String,
    hay: String,
}

/// Opens Citation over every entry of the deck's bibliography.
/// `params["entries"]`: what `cite.insert` without keys found in the deck's bibliography.
pub(crate) fn open(_app: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
    let mut session_rows: Vec<Row> = Vec::new();
    if let Some(found) = params["entries"].as_array() {
        for e in found {
            let key = e["key"].as_str().unwrap_or("").to_owned();
            let label = e["label"].as_str().unwrap_or("").to_owned();
            let title = e["title"].as_str().unwrap_or("").to_owned();
            let hay = format!("{key} {label} {title} {}", e["year"].as_str().unwrap_or("")).to_lowercase();
            session_rows.push(Row { key, label, title, hay });
        }
    }
    let rows = std::sync::Arc::new(session_rows);
    let fields = DialogFields::from_pairs([("query", String::new()), ("keys", String::new())]);
    HostedParamDialog::new(ctx, "cite", fields, move |fields| {
        let rows = rows.clone();
        let params = vec![
            Param::new("query", tl!("Find"), ParamKind::text("")).full_width(),
            Param::custom("keys", "Entries", move |ui, fields, _| {
                let words: Vec<String> = fields.text("query").unwrap_or("").to_lowercase().split_whitespace().map(str::to_owned).collect();
                let shown: Vec<Row> = rows.iter().filter(|r| words.iter().all(|w| r.hay.contains(w.as_str()))).take(SHOWN).cloned().collect();
                let heading = Text::new(if rows.is_empty() {
                    tl!("No bibliography yet: choose a .bib file with Insert ▸ Bibliography…")
                } else {
                    tl!("Choose one entry or more:")
                })
                .show(ui);
                let current: Vec<String> = fields.text("keys").unwrap_or("").split(',').filter(|k| !k.is_empty()).map(str::to_owned).collect();
                let mut selection = Selection::default();
                for k in &current {
                    selection.items.push(k.clone());
                }
                let source = keyed(&shown, |r| r.key.clone()).with_text(|r| std::borrow::Cow::Owned(format!("{} {}", r.label, r.title)));
                let out = List::new("Entries").select(SelectMode::Multi).max_rows(12).selection(Bind::bound(&mut selection)).show_items(
                    ui,
                    &source,
                    &mut |key, _| {
                        let row = shown.iter().find(|r| &r.key == key);
                        ListRow::new(row.map_or_else(|| key.clone(), |r| format!("{}  {}", r.label, r.title))).detail(key.clone())
                    },
                );
                if selection.items != current {
                    fields.set("keys", selection.items.join(","));
                }
                heading.union(out.response)
            })
            .full_width(),
            Param::new("textual", tl!("In the sentence (\\citet): “Aoki et al. [2019]”"), ParamKind::bool(false)),
        ];
        ParamDialog::new("cite", tl!("Citation"), params).layout(ParamLayout::Document).caption_column(true).values(Bind::bound(fields))
    })
}

/// Cites the chosen entries at the caret.
pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _host: &mut DialogHost) -> Result<(), String> {
    let keys: Vec<&str> = result.fields.text("keys").unwrap_or("").split(',').filter(|k| !k.is_empty()).collect();
    if keys.is_empty() {
        return Err(tl!("Choose an entry to cite").to_owned());
    }
    app.run("cite.insert", json!({"keys": keys, "textual": result.fields.bool("textual").unwrap_or(false)})).map(|_| ())
}
