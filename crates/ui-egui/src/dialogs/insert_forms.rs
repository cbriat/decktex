use crate::SlideApp;
use craft::ui::contract::Bind;
use craft::ui::dialog::DialogHost;
use craft::ui::patterns::form_dialogs::{DialogFields, FieldValue, HostedParamDialog, Param, ParamDialog, ParamKind, ParamLayout, ParamResult};
use egui::Context;
use serde_json::{Value, json};

fn form(ctx: &Context, id: &'static str, title: &'static str, fields: DialogFields, rows: Vec<Param>, ok: &'static str) -> HostedParamDialog {
    // The title and OK button are looked up each frame; the rows in the language the form opened in.
    HostedParamDialog::new(ctx, id, fields, move |fields| {
        ParamDialog::new(id, crate::i18n::t(title), rows.clone())
            .values(Bind::bound(fields))
            .layout(ParamLayout::Document)
            .caption_column(true)
            .ok_label(crate::i18n::t(ok).to_owned().into())
    })
}

/// The table dimensions form.
pub(crate) mod table {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// Opens the table dimensions with positive row and column counts.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, _: &Value) -> HostedParamDialog {
        form(
            ctx,
            "table",
            "Insert Table",
            DialogFields::new(),
            vec![
                Param::new("cols", tl!("Number of columns:"), ParamKind::int(Some(1), None, 5)),
                Param::new("rows", tl!("Number of rows:"), ParamKind::int(Some(1), None, 2)),
            ],
            "Insert",
        )
    }

    /// Inserts a table with the accepted dimensions.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        app.run("insert.table", json!({"rows": result.fields.int("rows"), "cols": result.fields.int("cols")})).map(|_| ())
    }
}

/// The comment composition form.
pub(crate) mod comment {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// Opens a multiline comment editor.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, _: &Value) -> HostedParamDialog {
        form(
            ctx,
            "comment",
            "New Comment",
            DialogFields::new(),
            vec![Param::new("text", tl!("Comment"), ParamKind::text("")).multiline(4).hint(tl!("Comment")).full_width()],
            "Post",
        )
    }

    /// Posts nonblank text and shows its comment pane.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        let text = result.fields.text("text").unwrap_or_default();
        if !text.trim().is_empty() {
            app.run("comment.add", json!({"text": text}))?;
            app.ui.pane = Some("comments".into());
        }
        Ok(())
    }
}

/// The outline insertion form.
pub(crate) mod outline {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// Opens an outline editor that preserves indentation.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, _: &Value) -> HostedParamDialog {
        form(
            ctx,
            "outline",
            "Slides from Outline",
            DialogFields::new(),
            vec![
                Param::read_only_text(
                    "note",
                    "",
                    tl!("Paste or type an outline. Unindented lines become slide titles; tab-indented lines become bullets."),
                )
                .full_width(),
                Param::new("text", tl!("Outline"), ParamKind::text("")).multiline(10).mono().hint(tl!("Outline")).full_width(),
            ],
            "Insert",
        )
    }

    /// Inserts slides from the accepted outline.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        app.run("slide.fromOutline", json!({"text": result.fields.text("text").unwrap_or_default()})).map(|_| ())
    }
}

fn rename(ctx: &Context, params: &Value, id: &'static str, title: &'static str, target: Option<&'static str>) -> HostedParamDialog {
    let mut fields = DialogFields::from_pairs([("name", params.get("name").and_then(Value::as_str).unwrap_or_default())]);
    let mut rows = vec![Param::new("name", tl!("Name:"), ParamKind::text(""))];
    if let Some(key) = target {
        // The target travels with its answer, including section index zero.
        fields.set(key, FieldValue::Json(params.get(key).cloned().unwrap_or_default()));
        rows.push(Param::new(key, key, ParamKind::int(Some(0), None, 0)).shown(false));
    }
    form(ctx, id, title, fields, rows, "Rename")
}

fn finish_rename(app: &mut SlideApp, result: &ParamResult) -> Result<(), String> {
    let fields = &result.fields;
    let name = fields.text("name").unwrap_or_default();
    let (command, params) = if fields.contains("index") {
        ("section.rename", json!({"index": fields.get("index"), "name": name}))
    } else if fields.contains("id") {
        ("shape.rename", json!({"id": fields.get("id"), "name": name}))
    } else {
        ("master.renameLayout", json!({"name": name}))
    };
    app.run(command, params).map(|_| ())
}

/// The section rename form.
pub(crate) mod rename_section {
    use super::{Context, DialogHost, HostedParamDialog, ParamResult, SlideApp, Value, finish_rename, rename};

    /// Opens a name editor carrying the section index.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
        rename(ctx, params, "renameSection", "Rename Section", Some("index"))
    }

    /// Renames the section carried by the answer.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        finish_rename(app, result)
    }
}

/// The shape rename form.
pub(crate) mod rename_shape {
    use super::{Context, DialogHost, HostedParamDialog, ParamResult, SlideApp, Value, finish_rename, rename};

    /// Opens a name editor carrying the shape id.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
        rename(ctx, params, "renameShape", "Rename", Some("id"))
    }

    /// Renames the shape carried by the answer.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        finish_rename(app, result)
    }
}

/// The layout rename form.
pub(crate) mod rename_layout {
    use super::{Context, DialogHost, HostedParamDialog, ParamResult, SlideApp, Value, finish_rename, rename};

    /// Opens the layout name editor.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
        rename(ctx, params, "renameLayout", "Rename Layout", None)
    }

    /// Renames the active layout.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        finish_rename(app, result)
    }
}

/// The linear equation insertion form.
pub(crate) mod equation {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// Opens the equation editor with its linear notation guide.
    pub(crate) fn open(_: &SlideApp, ctx: &Context, _: &Value) -> HostedParamDialog {
        form(
            ctx,
            "equation",
            "Equation",
            DialogFields::new(),
            vec![
                Param::read_only_text("note", "", tl!("Type an equation in linear form (e.g. a^2+b^2=c^2, x=(-b±√(b^2-4ac))/2a).")).full_width(),
                Param::new("eq", tl!("Equation"), ParamKind::text("")).hint(tl!("Equation")).full_width(),
            ],
            "Insert",
        )
    }

    /// Inserts and formats a nonempty equation through registered commands.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        let text = result.fields.text("eq").unwrap_or_default();
        if text.is_empty() {
            return Ok(());
        }
        let pretty = crate::dialogs::equation::pretty_equation(text);
        let size = app.session.active().map(|s| s.doc.slide_size).unwrap_or(deckcraft_model::defaults::WIDE);
        app.run("insert.textBox", json!({"rect": [size.width / 2.0 - 150.0, size.height / 2.0 - 25.0, 300, 50], "text": pretty}))?;
        app.run("text.exit", json!({}))?;
        app.run("format.font", json!({"family": "Liberation Serif"}))?;
        app.run("format.italic", json!({"on": true}))?;
        app.run("format.size", json!({"size": 28})).map(|_| ())
    }
}

/// The diagram insertion form.
pub(crate) mod smartart {
    use super::{Bind, Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    /// Opens a layout gallery alongside the item editor. Picking a tile changes only the form.
    pub(crate) fn open(app: &SlideApp, ctx: &Context, _: &Value) -> HostedParamDialog {
        use crate::ribbon::diagram_thumbs::DiagramThumbs;
        use crate::ribbon::{diagram_layout_selection, diagram_layout_tiles};

        let source = app.session.active().map(|active| (active.doc.clone(), active.selection.slide));
        let kind = Param::custom("kind", tl!("Graphic"), move |ui, fields, _| {
            let Some((doc, slide)) = &source else { return ui.response() };
            let pictures = DiagramThumbs::new(doc, *slide, "", "", None);
            let current = fields.text("kind").unwrap_or("process");
            let mut selection = diagram_layout_selection(current);
            let shown = diagram_layout_tiles(ui, "insert.smartArt", &pictures, Bind::bound(&mut selection), 5);
            if let Some(kind) = selection.lead.filter(|kind| *kind != current) {
                fields.set("kind", kind);
            }
            shown.response.response
        })
        .opens_with("process")
        .full_width();
        form(
            ctx,
            "smartart",
            "Choose a Diagram Graphic",
            DialogFields::new(),
            vec![
                Param::read_only_text("note", "", tl!("Pick a graphic; type one item per line.")).full_width(),
                kind,
                Param::new("text", tl!("Diagram items"), ParamKind::text("Plan\nBuild\nLaunch")).multiline(5).hint(tl!("Diagram items")).full_width(),
            ],
            "Insert",
        )
    }

    /// Inserts the nonblank lines without trimming their contents.
    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        let fields = &result.fields;
        let items: Vec<_> = fields.text("text").unwrap_or_default().lines().filter(|line| !line.trim().is_empty()).collect();
        app.run("insert.smartArt", json!({"kind": fields.text("kind"), "items": items}))?;
        app.ui.pane = Some("smartart".into());
        Ok(())
    }
}

/// The LaTeX editor of a LaTeX box: its source and type size, applied to the slide a moment after
/// typing stops, with TeX's messages. Modeless, so the slide stays in reach.
pub(crate) mod latex {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// How long typing must pause before the slide is re-typeset.
    const SETTLE: Duration = Duration::from_millis(400);

    /// The text last seen in the editor and since when it has not changed.
    static TYPED: Mutex<Option<(String, f64, Instant)>> = Mutex::new(None);

    fn shape_id(fields: &DialogFields) -> Option<u32> {
        fields.number("id").and_then(|v| (v >= 0.0 && v <= f64::from(u32::MAX)).then_some(v as u32))
    }

    /// The box's current source and size.
    fn current(app: &SlideApp, id: u32) -> Option<(String, f64)> {
        let doc = &app.session.active()?.doc;
        doc.slides.iter().find_map(|s| deckcraft_model::find_shape(&s.shapes, deckcraft_model::ShapeId(id))).and_then(|sh| {
            let l = sh.text.as_ref()?.latex.as_ref()?;
            Some((l.source.clone(), l.size()))
        })
    }

    pub(crate) fn open(app: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
        let id = params.get("id").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok()).unwrap_or(0);
        let (source, size) = current(app, id).unwrap_or_else(|| (String::new(), 11.0));
        if let Ok(mut t) = TYPED.lock() {
            *t = None;
        }
        let mut fields = DialogFields::new();
        fields.set("id", f64::from(id));
        fields.set("source", source);
        fields.set("size", size);
        let messages = Param::custom("messages", tl!("TeX"), move |ui, _fields, _| {
            let shown = ui.vertical(|ui| {
                if deckcraft_engine::tex::busy() {
                    ui.weak(tl!("Typesetting…"));
                }
                let messages = deckcraft_engine::tex::messages(id);
                match messages.as_deref() {
                    None | Some([]) if !deckcraft_engine::tex::busy() => {
                        ui.weak(tl!("No messages."));
                    }
                    Some(list) => {
                        for m in list.iter().take(12) {
                            let line = m.line.map(|l| format!("{} {l}: ", crate::i18n::t("line"))).unwrap_or_default();
                            let color = if m.error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color };
                            ui.colored_label(color, format!("{line}{}", m.text));
                        }
                    }
                    None => {}
                }
            });
            shown.response
        })
        .full_width();
        form(
            ctx,
            "latex",
            "LaTeX",
            fields,
            vec![
                Param::read_only_text("note", "", tl!("TeX typesets this box: text, $inline$ and \\[display\\] mathematics, environments."))
                    .full_width(),
                Param::new("source", tl!("LaTeX"), ParamKind::text("")).multiline(12).hint(tl!("LaTeX")).full_width(),
                Param::new("size", tl!("Type size (pt)"), ParamKind::number(Some(2.0), Some(400.0), 11.0, 1.0, 1)),
                messages,
            ],
            "Done",
        )
        .modeless()
    }

    /// Apply the editor's text and size to the box when they changed and typing has paused.
    pub(crate) fn each_pass(app: &mut SlideApp, ctx: &Context, dialog: &mut HostedParamDialog) {
        let fields = dialog.fields();
        let Some(id) = shape_id(fields) else { return };
        let source = fields.text("source").unwrap_or_default().to_owned();
        let size = fields.number("size").unwrap_or(11.0);
        let Some((have, have_size)) = current(app, id) else { return };
        if source == have && (size - have_size).abs() < 1e-9 {
            return;
        }
        let settled = {
            let Ok(mut t) = TYPED.lock() else { return };
            match t.as_ref() {
                Some((s, z, since)) if *s == source && (*z - size).abs() < 1e-9 => since.elapsed() >= SETTLE,
                _ => {
                    *t = Some((source.clone(), size, Instant::now()));
                    false
                }
            }
        };
        if !settled {
            ctx.request_repaint_after(SETTLE);
            return;
        }
        apply(app, id, &source, size, have != source, (size - have_size).abs() >= 1e-9);
    }

    fn apply(app: &mut SlideApp, id: u32, source: &str, size: f64, text: bool, sized: bool) {
        if text && let Err(e) = app.run("latex.setSource", json!({"id": id, "source": source})) {
            log::warn!("LaTeX editor: {e}");
        }
        if sized && let Err(e) = app.run("latex.setSize", json!({"id": id, "size": size})) {
            log::warn!("LaTeX editor: {e}");
        }
    }

    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        let Some(id) = shape_id(&result.fields) else { return Ok(()) };
        let source = result.fields.text("source").unwrap_or_default().to_owned();
        let size = result.fields.number("size").unwrap_or(11.0);
        if let Some((have, have_size)) = current(app, id) {
            apply(app, id, &source, size, have != source, (size - have_size).abs() >= 1e-9);
        }
        Ok(())
    }
}

/// The deck's LaTeX preamble: what comes before `\begin{document}` for every LaTeX box.
pub(crate) mod latex_preamble {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};

    pub(crate) fn open(app: &SlideApp, ctx: &Context, _: &Value) -> HostedParamDialog {
        let preamble = app.session.active().map(|d| deckcraft_engine::tex::preamble(&d.doc).to_owned()).unwrap_or_default();
        let mut fields = DialogFields::new();
        fields.set("preamble", preamble);
        form(
            ctx,
            "latexPreamble",
            "LaTeX Preamble",
            fields,
            vec![
                Param::read_only_text(
                    "note",
                    "",
                    tl!("Everything before \\begin{document}: class, packages, fonts and macros, shared by every LaTeX box of the deck."),
                )
                .full_width(),
                Param::new("preamble", tl!("Preamble"), ParamKind::text("")).multiline(14).hint(tl!("Preamble")).full_width(),
            ],
            "OK",
        )
    }

    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        let preamble = result.fields.text("preamble").unwrap_or_default();
        app.run("latex.setPreamble", json!({"preamble": preamble})).map(|_| ())
    }
}
