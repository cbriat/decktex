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

/// The equation editor: the LaTeX of one equation in a text (`$…$`, or `$$…$$` on its own
/// line), applied a moment after typing stops, with TeX's messages. Modeless.
pub(crate) mod equation {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form, json};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    const SETTLE: Duration = Duration::from_millis(400);
    static TYPED: Mutex<Option<(String, bool, bool, Instant)>> = Mutex::new(None);
    /// Templates from the Equation tab waiting to go in at the field's caret.
    static INSERTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
    /// Where the field's caret starts (a character index), taken by its first pass.
    static START: Mutex<Option<usize>> = Mutex::new(None);

    /// The LaTeX field's widget id, as its last pass reported it.
    static FIELD: Mutex<Option<egui::Id>> = Mutex::new(None);

    /// Puts `template` (`#` marking its empty places) at the open editor's caret.
    pub(crate) fn insert(ctx: &Context, template: &str) {
        if let Ok(mut q) = INSERTS.lock() {
            q.push(template.to_owned());
        }
        ctx.request_repaint();
    }

    /// The LaTeX field: a text box whose caret the Equation tab inserts at.
    fn latex_field(ui: &mut egui::Ui, fields: &mut DialogFields) -> egui::Response {
        use craft::ui::contract::{Bind, Props as _, Show as _, Sizing};
        use egui::text::{CCursor, CCursorRange};
        let ctx = ui.ctx().clone();
        let mut text = fields.text("latex").unwrap_or_default().to_owned();
        let mut focus = false;
        let field = FIELD.lock().ok().and_then(|f| *f);
        let start = START.lock().ok().and_then(|mut s| s.take());
        let inserts = INSERTS.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
        if let Some(id) = field {
            let mut state = egui::text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
            if let Some(at) = start {
                state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(at.min(text.chars().count())))));
                focus = true;
            }
            for template in &inserts {
                let end = text.chars().count();
                let (a, b) = state.cursor.char_range().map_or((end, end), |r| (r.primary.index.into(), r.secondary.index.into()));
                let (spliced, caret) = crate::ribbon::equation_splice(&text, a, b, template);
                text = spliced;
                state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(caret))));
                focus = true;
            }
            if focus {
                state.store(&ctx, id);
            }
        } else if let Ok(mut s) = START.lock() {
            // The field's id is known from its first pass: place the caret then.
            *s = start;
            if let Ok(mut q) = INSERTS.lock() {
                q.extend(inserts);
            }
            ctx.request_repaint();
        }
        let shown = craft::ui::text::TextField::new(tl!("LaTeX"), Bind::bound(&mut text))
            .lines(4)
            .mono()
            .placeholder(tl!("LaTeX"))
            .sizing(Sizing::FillWidth)
            .show(ui);
        let response = shown.response;
        if let Ok(mut f) = FIELD.lock() {
            *f = Some(response.id);
        }
        if focus {
            response.request_focus();
        }
        if fields.text("latex") != Some(text.as_str()) {
            fields.set("latex", text);
        }
        response
    }

    /// (shape, paragraph, character) of the equation the editor is for.
    fn place(fields: &DialogFields) -> Option<(u32, usize, usize)> {
        let n = |k: &str| fields.number(k).filter(|v| *v >= 0.0).map(|v| v as u64);
        Some((u32::try_from(n("id")?).ok()?, usize::try_from(n("para")?).ok()?, usize::try_from(n("ch")?).ok()?))
    }

    /// The equation's current LaTeX, style (displayed, numbered) and TeX's messages.
    fn current(app: &mut SlideApp, at: (u32, usize, usize)) -> Option<(String, bool, bool, Vec<(bool, String)>)> {
        let r = app.run("text.equation", json!({"id": at.0, "para": at.1, "ch": at.2})).ok()?;
        let messages = r.get("messages").and_then(Value::as_array).map(|a| {
            a.iter()
                .map(|m| (m.get("error").and_then(Value::as_bool).unwrap_or(false), m.get("text").and_then(Value::as_str).unwrap_or("").to_owned()))
                .collect()
        });
        Some((
            r.get("latex")?.as_str()?.to_owned(),
            r.get("display").and_then(Value::as_bool).unwrap_or(false),
            r.get("numbered").and_then(Value::as_bool).unwrap_or(false),
            messages.unwrap_or_default(),
        ))
    }

    pub(crate) fn open(app: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
        let n = |k: &str| params.get(k).and_then(Value::as_u64).unwrap_or(0) as f64;
        let mut fields = DialogFields::new();
        fields.set("id", n("id"));
        fields.set("para", n("para"));
        fields.set("ch", n("ch"));
        // The source as the document has it (read without a command: `open` can't mutate).
        let at = (n("id") as u32, n("para") as usize, n("ch") as usize);
        let (latex, display, numbered) = app
            .session
            .active()
            .and_then(|d| d.doc.slides.iter().find_map(|s| deckcraft_model::find_shape(&s.shapes, deckcraft_model::ShapeId(at.0))))
            .and_then(|sh| sh.text.as_ref())
            .and_then(|b| b.paragraphs.get(at.1))
            .and_then(|p| {
                let mut c = 0;
                p.runs.iter().find_map(|r| {
                    let hit = (c == at.2).then(|| match &r.kind {
                        deckcraft_model::text::RunKind::Equation { latex, display, numbered } => Some((latex.clone(), *display, *numbered)),
                        _ => None,
                    });
                    c += r.char_len();
                    hit.flatten()
                })
            })
            .unwrap_or_default();
        let start = params.get("caret").and_then(Value::as_u64).map_or(latex.chars().count(), |c| c as usize);
        if let Ok(mut s) = START.lock() {
            *s = Some(start);
        }
        if let Ok(mut q) = INSERTS.lock() {
            q.clear();
        }
        if let Ok(mut f) = FIELD.lock() {
            *f = None;
        }
        fields.set("latex", latex.clone());
        fields.set("display", display);
        fields.set("numbered", numbered);
        if let Ok(mut t) = TYPED.lock() {
            *t = None;
        }
        let messages = Param::custom("messages", tl!("TeX"), move |ui, fields, _| {
            let shown = ui.vertical(|ui| {
                let busy = deckcraft_engine::tex::busy();
                if busy {
                    ui.weak(tl!("Typesetting…"));
                }
                let list: Vec<(bool, String)> = fields
                    .text("messagesText")
                    .map(|t| t.lines().filter(|l| !l.is_empty()).map(|l| (l.starts_with('!'), l.trim_start_matches('!').to_owned())).collect())
                    .unwrap_or_default();
                if list.is_empty() && !busy {
                    ui.weak(tl!("No messages."));
                }
                for (error, text) in list.iter().take(8) {
                    let color = if *error { ui.visuals().error_fg_color } else { ui.visuals().warn_fg_color };
                    ui.colored_label(color, text);
                }
            });
            shown.response
        })
        .full_width();
        form(
            ctx,
            "equation",
            "Equation",
            fields,
            vec![
                Param::read_only_text("note", "", tl!("LaTeX, without dollars: \\frac{a}{b}, x^2, \\int_0^1 f(t)\\,dt.")).full_width(),
                Param::custom("latex", tl!("LaTeX"), |ui, fields, _| latex_field(ui, fields)).opens_with(latex).full_width(),
                Param::new("display", tl!("Display (own line)"), ParamKind::bool(false)),
                Param::new("numbered", tl!("Numbered (display only)"), ParamKind::bool(false)),
                Param::read_only_text(
                    "labels",
                    "",
                    tl!("\\label{name} in the LaTeX numbers it; type \\ref{name} or \\eqref{name} in the text to refer to it."),
                )
                .full_width(),
                messages,
            ],
            "Done",
        )
        .modeless()
    }

    pub(crate) fn each_pass(app: &mut SlideApp, ctx: &Context, dialog: &mut HostedParamDialog) {
        let fields = dialog.fields().clone();
        let Some(at) = place(&fields) else { return };
        let latex = fields.text("latex").unwrap_or_default().to_owned();
        let display = fields.bool("display").unwrap_or(false);
        let numbered = fields.bool("numbered").unwrap_or(false);
        let Some((have, have_display, have_numbered, messages)) = current(app, at) else { return };
        // TeX's messages, kept in a hidden field the messages row reads.
        let text: String = messages.iter().map(|(e, t)| format!("{}{t}\n", if *e { "!" } else { "" })).collect();
        if dialog.fields().text("messagesText") != Some(text.as_str()) {
            dialog.set_field("messagesText", text.into());
        }
        if latex == have && display == have_display && numbered == have_numbered {
            if deckcraft_engine::tex::busy() {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            return;
        }
        let settled = {
            let Ok(mut t) = TYPED.lock() else { return };
            match t.as_ref() {
                Some((s, d, n, since)) if *s == latex && *d == display && *n == numbered => since.elapsed() >= SETTLE,
                _ => {
                    *t = Some((latex.clone(), display, numbered, Instant::now()));
                    false
                }
            }
        };
        if !settled {
            ctx.request_repaint_after(SETTLE);
            return;
        }
        if let Err(e) =
            app.run("text.setEquation", json!({"id": at.0, "para": at.1, "ch": at.2, "latex": latex, "display": display, "numbered": numbered}))
        {
            log::warn!("equation editor: {e}");
        }
    }

    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        commit(app, &result.fields)
    }

    /// What Done does: apply the editor's LaTeX and style to the equation (also Cmd+Enter).
    pub(crate) fn commit(app: &mut SlideApp, fields: &DialogFields) -> Result<(), String> {
        let Some(at) = place(fields) else { return Ok(()) };
        // A newline the shortcut may have typed is a space in mathematics: drop it at the end.
        let latex = fields.text("latex").unwrap_or_default().trim_end().to_owned();
        let display = fields.bool("display").unwrap_or(false);
        let numbered = fields.bool("numbered").unwrap_or(false);
        if let Some((have, have_display, have_numbered, _)) = current(app, at)
            && (have != latex || have_display != display || have_numbered != numbered)
        {
            app.run("text.setEquation", json!({"id": at.0, "para": at.1, "ch": at.2, "latex": latex, "display": display, "numbered": numbered}))?;
        }
        Ok(())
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
        commit(app, &result.fields)
    }

    /// What Done does: apply the editor's source and size to the box (also Cmd+Enter).
    pub(crate) fn commit(app: &mut SlideApp, fields: &DialogFields) -> Result<(), String> {
        let Some(id) = shape_id(fields) else { return Ok(()) };
        let source = fields.text("source").unwrap_or_default().trim_end().to_owned();
        let size = fields.number("size").unwrap_or(11.0);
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

/// The online video form: a link, the part to keep and the quality; the link is checked as it is
/// typed (title, length, licence) before anything is downloaded.
pub(crate) mod online_video {
    use super::{Context, DialogFields, DialogHost, HostedParamDialog, Param, ParamKind, ParamResult, SlideApp, Value, form};
    use crate::online_video::{Request, Stage, get, is_link, parse_time};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    const SETTLE: Duration = Duration::from_millis(600);
    /// The link typed last and when, so a check starts once typing pauses.
    static TYPED: Mutex<Option<(String, Instant)>> = Mutex::new(None);

    pub(crate) fn open(app: &SlideApp, ctx: &Context, _params: &Value) -> HostedParamDialog {
        if let Ok(mut t) = TYPED.lock() {
            *t = None;
        }
        let jobs = app.online_video.clone();
        let download = Param::custom("download", tl!("Download"), move |ui, _fields, _| {
            use craft::ui::buttons::Button;
            use craft::ui::contract::Show as _;
            use craft::ui::display::{Shade, Text};
            use craft::ui::runtime::env::Word;
            let stage = get(&jobs.download);
            let shown = ui.horizontal(|ui| {
                let what = match stage {
                    Stage::Downloading(_) => Some(tl!("Downloading")),
                    Stage::Converting(_) => Some(tl!("Converting")),
                    _ => None,
                };
                match what {
                    Some(what) => {
                        let percent = jobs.fraction().map_or_else(String::new, |f| format!(" {:.0}%", f * 100.0));
                        Text::new(format!("{what}…{percent}")).show(ui);
                        if Button::new(tl!("Cancel Download")).show(ui).clicked() {
                            jobs.cancel_download();
                        }
                    }
                    None => {
                        Text::new(Word::plain(tl!("No download under way."))).shade(Shade::Muted).show(ui);
                    }
                }
            });
            shown.response
        })
        .full_width();
        let about = Param::custom("about", tl!("Video"), |ui, fields, _| {
            let text = fields.text("aboutText").unwrap_or_default().to_owned();
            use craft::ui::contract::Show as _;
            use craft::ui::display::{Shade, Text};
            use craft::ui::runtime::env::Word;
            use craft::ui::style::TypeRole;
            let shown = ui.vertical(|ui| {
                let mut lines = text.lines();
                match lines.next() {
                    Some(first) if !first.is_empty() => {
                        Text::new(first.to_owned()).role(TypeRole::BodyStrong).show(ui);
                    }
                    _ => {
                        Text::new(Word::plain(tl!("Paste a link to a YouTube video (or another site yt-dlp reads)."))).shade(Shade::Muted).show(ui);
                    }
                }
                for line in lines {
                    Text::new(line.to_owned()).show(ui);
                }
            });
            shown.response
        })
        .full_width();
        let quality = ParamKind::choice(
            vec![
                ("360".into(), crate::i18n::t("360p (smallest file)").into()),
                ("480".into(), crate::i18n::t("480p (smaller file)").into()),
                ("720".into(), crate::i18n::t("720p").into()),
                ("1080".into(), crate::i18n::t("1080p").into()),
                ("0".into(), crate::i18n::t("Best available").into()),
            ],
            Some("720".into()),
        );
        form(
            ctx,
            "onlineVideo",
            "Online Video",
            DialogFields::new(),
            vec![
                Param::new("url", tl!("Link"), ParamKind::text("")).hint(tl!("https://www.youtube.com/watch?v=…")).full_width(),
                about,
                Param::new("from", tl!("From"), ParamKind::text("")).hint(tl!("start (m:ss)")),
                Param::new("to", tl!("To"), ParamKind::text("")).hint(tl!("end (m:ss)")),
                Param::new("height", tl!("Quality"), quality),
                Param::new(
                    "compress",
                    tl!("Compression"),
                    ParamKind::choice(
                        vec![
                            ("none".into(), crate::i18n::t("None (as downloaded)").into()),
                            ("standard".into(), crate::i18n::t("Standard (re-encode, H.264)").into()),
                            ("strong".into(), crate::i18n::t("Strong (re-encode, much smaller)").into()),
                        ],
                        Some("none".into()),
                    ),
                )
                .tooltip(tl!("ffmpeg re-encodes the video at the chosen quality; a video larger than that, or not in H.264, is re-encoded anyway")),
                download,
                Param::read_only_text(
                    "note",
                    "",
                    tl!("Downloaded with yt-dlp on this computer and embedded in the presentation, so it plays offline. Leave From and To empty for the whole video."),
                )
                .full_width(),
            ],
            "Insert",
        )
    }

    pub(crate) fn each_pass(app: &mut SlideApp, ctx: &Context, dialog: &mut HostedParamDialog) {
        if matches!(get(&app.online_video.download), Stage::Downloading(_) | Stage::Converting(_)) {
            ctx.request_repaint_after(Duration::from_millis(300));
        }
        let url = dialog.fields().text("url").unwrap_or_default().trim().to_owned();
        // A check of the link once typing pauses, if it is not the one checked already.
        let checked_for = match get(&app.online_video.check) {
            Stage::Checking(u) | Stage::Checked(u, _) => Some(u),
            _ => None,
        };
        if is_link(&url) && checked_for.as_deref() != Some(url.as_str()) {
            let settled = match TYPED.lock() {
                Ok(mut t) => match t.as_ref() {
                    Some((u, since)) if *u == url => since.elapsed() >= SETTLE,
                    _ => {
                        *t = Some((url.clone(), Instant::now()));
                        false
                    }
                },
                Err(_) => false,
            };
            if settled {
                app.online_video.check(&url);
            } else {
                ctx.request_repaint_after(SETTLE);
            }
        }
        let about = if url.is_empty() {
            String::new()
        } else if !is_link(&url) {
            crate::i18n::t("This is not a web link yet.").to_owned()
        } else {
            match get(&app.online_video.check) {
                Stage::Checking(u) if u == url => crate::i18n::t("Checking the link…").to_owned(),
                Stage::Checked(u, Ok(info)) if u == url => format!("{}\n{}", info.summary(), info.licence_note()),
                Stage::Checked(u, Err(e)) if u == url => format!("{}\n{e}", crate::i18n::t("This link can't be read.")),
                _ => String::new(),
            }
        };
        if dialog.fields().text("aboutText") != Some(about.as_str()) {
            dialog.set_field("aboutText", about.into());
        }
    }

    /// The request the form describes, or why it isn't one.
    fn request(fields: &DialogFields) -> Result<Request, String> {
        let url = fields.text("url").unwrap_or_default().trim().to_owned();
        if !is_link(&url) {
            return Err(crate::i18n::t("Paste a web link (https://…) to the video.").to_owned());
        }
        Ok(Request {
            url,
            from: parse_time(fields.text("from").unwrap_or_default())?,
            to: parse_time(fields.text("to").unwrap_or_default())?,
            height: fields.text("height").and_then(|h| h.parse().ok()).unwrap_or(720),
            compress: crate::online_video::Compress::parse(fields.text("compress").unwrap_or("none"))?,
        })
    }

    pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _: &mut DialogHost) -> Result<(), String> {
        let req = request(&result.fields)?;
        app.online_video.download(req)?;
        app.set_status(crate::i18n::t("Downloading the video… it is inserted when it is ready.").to_owned());
        Ok(())
    }
}
