//! The application menu bar at the top of the screen (macOS): File, Edit, View, Insert, Format,
//! Arrange, Slide Show, Window and Help, laid out by craft-menu the way Mac apps lay them out (the
//! DeckCraft menu with About, Settings, Hide and Quit; Window and Help with the system's items).
//!
//! Every item runs one of the app's commands, fired as the ribbon fires them
//! (`FireSource::Menu`), so a menu item and its ribbon button do the same thing. The items carry
//! no key equivalents: the app's own keyboard handling keeps every shortcut as it is (a Mac menu
//! takes the keys of its items before the window sees them, text fields included).

use craft::menu::{Item, ItemRole, Menu, MenuBar, MenuRole, Node};
use craft::ui::runtime::commands::CommandRef;
use serde_json::{Value, json};

fn t(english: &str) -> String {
    crate::i18n::t(english).to_owned()
}

/// An item running command `id`.
fn item(id: &str, label: &str) -> Node {
    Node::Item(Item::new(CommandRef::from(id), t(label)))
}

/// An item running command `id` with `params`.
fn item_with(id: &str, params: Value, label: &str) -> Node {
    Node::Item(Item::new(CommandRef::with_params(id, params), t(label)))
}

/// An item opening the dialog `dialog`.
fn dialog(dialog: &str, label: &str) -> Node {
    item_with("app.dialog", json!({"id": dialog}), label)
}

/// The app's menus, before the platform layout.
pub(crate) fn bar() -> MenuBar {
    let sep = || Node::Separator;
    let mut bar = MenuBar::new(vec![
        Menu::new(
            t("File"),
            vec![
                item("file.new", "New Presentation"),
                item("app.openDialog", "Open…"),
                item("app.closePresentation", "Close Presentation"),
                sep(),
                item("file.save", "Save"),
                item("app.saveAsDialog", "Save As…"),
                item("app.exportDialog", "Export…"),
                sep(),
                item("app.print", "Print…"),
            ],
        )
        .role(MenuRole::File),
        Menu::new(
            t("Edit"),
            vec![
                item("edit.undo", "Undo"),
                item("edit.redo", "Redo"),
                sep(),
                item("edit.cut", "Cut"),
                item("edit.copy", "Copy"),
                item("edit.paste", "Paste"),
                item("app.pasteSpecial", "Paste Special…"),
                item("edit.duplicate", "Duplicate"),
                item("edit.delete", "Delete"),
                item("edit.selectAll", "Select All"),
                sep(),
                item("app.find", "Find…"),
                item("app.replace", "Replace…"),
            ],
        )
        .role(MenuRole::Edit),
        Menu::new(
            t("View"),
            vec![
                item("view.normal", "Normal"),
                item("view.outline", "Outline"),
                item("view.sorter", "Slide Sorter"),
                item("view.notesPage", "Notes Page"),
                item("view.reading", "Reading View"),
                sep(),
                item("view.slideMaster", "Slide Master"),
                sep(),
                item("view.ruler", "Ruler"),
                item("view.gridlines", "Gridlines"),
                item("view.guides", "Guides"),
                item("view.notes", "Notes"),
                sep(),
                item("view.zoomIn", "Zoom In"),
                item("view.zoomOut", "Zoom Out"),
                item("view.fit", "Fit to Window"),
                sep(),
                item("view.dark", "Dark Mode"),
            ],
        )
        .role(MenuRole::View),
        Menu::new(
            t("Insert"),
            vec![
                item("slide.new", "New Slide"),
                item("slide.duplicate", "Duplicate Slide"),
                sep(),
                item("insert.textBox", "Text Box"),
                item("text.insertEquation", "Equation"),
                item_with("text.insertEquation", json!({"display": true}), "Display Equation"),
                Node::submenu(
                    t("LaTeX"),
                    vec![
                        item_with("latex.setup", json!({"aspect": "16:9"}), "Beamer Page 16:9"),
                        item_with("latex.setup", json!({"aspect": "4:3"}), "Beamer Page 4:3"),
                        item("latex.editPreamble", "Preamble…"),
                        item("latex.insertBox", "LaTeX Box"),
                        Node::Separator,
                        item_with("text.convertMath", json!({"all": true}), "Convert Imported Equations to LaTeX"),
                    ],
                ),
                sep(),
                item("app.insertPictureDialog", "Picture…"),
                item("app.insertVideoDialog", "Video…"),
                item("app.insertOnlineVideo", "Online Video…"),
                item("app.onlineVideoCancel", "Cancel Video Download"),
                item("app.insertAudioDialog", "Audio…"),
                dialog("table", "Table…"),
                item("insert.chart", "Chart"),
                sep(),
                dialog("symbol", "Symbol…"),
                item("insert.hyperlink", "Link…"),
                item("insert.slideNumber", "Slide Number"),
                item("insert.dateTime", "Date & Time"),
            ],
        ),
        Menu::new(
            t("Format"),
            vec![
                item("format.fontDialog", "Font…"),
                item("format.paragraphDialog", "Paragraph…"),
                sep(),
                item("format.bold", "Bold"),
                item("format.italic", "Italic"),
                item("format.underline", "Underline"),
                sep(),
                item("format.alignLeft", "Align Left"),
                item("format.alignCenter", "Center"),
                item("format.alignRight", "Align Right"),
                item("format.justify", "Justify"),
                sep(),
                item("format.bullets", "Bullets"),
                item("format.numbering", "Numbering"),
                sep(),
                dialog("slideSize", "Slide Size…"),
            ],
        ),
        Menu::new(
            t("Arrange"),
            vec![
                item("arrange.bringToFront", "Bring to Front"),
                item("arrange.bringForward", "Bring Forward"),
                item("arrange.sendBackward", "Send Backward"),
                item("arrange.sendToBack", "Send to Back"),
                sep(),
                item("arrange.group", "Group"),
                item("arrange.ungroup", "Ungroup"),
                sep(),
                item("arrange.rotateRight", "Rotate Right 90°"),
                item("arrange.rotateLeft", "Rotate Left 90°"),
                item("arrange.flipHorizontal", "Flip Horizontal"),
                item("arrange.flipVertical", "Flip Vertical"),
            ],
        ),
        Menu::new(
            t("Slide Show"),
            vec![
                item("show.fromStart", "Play from Start"),
                item("show.fromCurrent", "Play from Current Slide"),
                item("show.presenter", "Presenter View"),
                sep(),
                Node::submenu(
                    t("Overlays"),
                    vec![
                        item("overlay.pause", "Pause Before"),
                        item("overlay.stepByStep", "One Item a Step"),
                        sep(),
                        item("overlay.clear", "Clear Overlays"),
                    ],
                ),
                sep(),
                item("show.setup", "Set Up Slide Show…"),
            ],
        ),
        Menu::new(t("Window"), vec![item("view.newWindow", "New Window")]).role(MenuRole::Window),
        Menu::new(t("Help"), vec![item("app.palette", "Search Commands…"), sep(), item("app.donate", "Support DeckTeX on Ko-fi")])
            .role(MenuRole::Help),
        // The items the Mac layout moves to the DeckCraft menu.
        Menu::new(t("DeckTeX"), vec![item("app.about", "About DeckTeX"), item("app.preferences", "Settings…")]).role(MenuRole::App),
    ]);
    bar.tag_item(&CommandRef::from("app.about"), ItemRole::About);
    bar.tag_item(&CommandRef::from("app.preferences"), ItemRole::Settings);
    bar
}

/// Install the menu bar (macOS; nothing elsewhere). Call once, on the main thread, before the first frame.
pub(crate) fn install(ctx: &egui::Context) -> Option<craft::menu::NativeMenu> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let layout = craft::menu::mac_layout(&bar(), &craft::menu::LayoutOptions::new("DeckTeX"));
    craft::menu::mac::install(ctx, &layout.bar)
}

/// Fire the commands chosen in the menu bar since the last pass.
pub(crate) fn pump(menu: &mut craft::menu::NativeMenu, ctx: &egui::Context) {
    menu.poll(ctx);
    for command in menu.take_clicks(ctx) {
        craft::ui::runtime::commands::fire(ctx, command, craft::ui::runtime::commands::FireSource::Menu);
    }
}

#[cfg(test)]
mod tests {
    use super::bar;

    /// Every menu item runs a command the app knows: an engine command or one of the window's own.
    #[test]
    fn every_item_runs_a_known_command() {
        let engine: Vec<&str> = deckcraft_engine::cmd::command_specs().iter().map(|c| c.id).collect();
        for item in bar().items() {
            let id = item.command.id.as_str();
            assert!(engine.contains(&id) || crate::app::catalog::is_ui_command(id), "unknown command `{id}`");
        }
    }
}
