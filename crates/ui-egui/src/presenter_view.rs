//! The presenter body shared by a local window and the browser popup.

use crate::presenter::Command;
use crate::show::commands::ShowCommands;
use crate::show::{Blank, GridSource};
use craft::i18n::{DateStyle, DateTime, TimeZone, Word, WordTemplate};
use craft::theme::Mode;
use craft::ui::buttons::{Button, ToggleButton};
use craft::ui::contract::{BodyCx, Gap, Pad, Props as _, Scroll, Show as _, ShowContainer as _, ThemeScope};
use craft::ui::display::{Picture, PictureSize, Shade, Text};
use craft::ui::layout::{CellAlign, RowAlign};
use craft::ui::layout_components::{Grid, Row, Stack};
use craft::ui::list::ThumbAspect;
use craft::ui::primitives::{CachedTexture, PaintShape, StrokeWidth, TextRun};
use craft::ui::runtime::commands::{CommandScope, CommandSet as _, CommandState, Commands as _};
use craft::ui::runtime::keys::{Intent, with_window_intents};
use craft::ui::style::{DataColor, SurfaceKind, TypeRole};
use deckcraft_model::text::TextBody;

/// The command scope installed by each presenter window, including a browser popup.
pub const SHOW_SCOPE: CommandScope = ShowCommands::SCOPE;

/// The current slide picture state.
#[derive(Clone, Copy)]
pub enum PreviewPic<'a> {
    /// The current picture is ready.
    Shown(&'a CachedTexture),
    /// The picture is being prepared.
    Pending,
}

/// The next slide picture state.
#[derive(Clone, Copy)]
pub enum NextPic<'a> {
    /// The next picture is ready.
    Shown(&'a CachedTexture),
    /// The picture is being prepared.
    Pending,
    /// There is no next slide.
    End,
}

/// The audience state displayed by the presenter window.
pub struct PresenterModel<'a> {
    /// Document slide aspect, falling back to 16:9 for invalid values.
    pub aspect: f32,
    /// Zero-based document slide index.
    pub slide: usize,
    /// Number of slides in the document.
    pub total: usize,
    /// Whether the audience has reached the end screen.
    pub ended: bool,
    /// Presenter timer elapsed seconds.
    pub elapsed: f64,
    /// Whether the presenter timer is paused.
    pub paused: bool,
    /// Current slide's formatted speaker notes.
    pub notes: &'a TextBody,
    /// Speaker notes size in points, relative to the editor's 12 point document base.
    pub notes_px: f32,
    /// Blank colour covering the audience picture.
    pub blank: Option<Blank>,
    /// Whether this presenter's All slides grid is open.
    pub grid: bool,
    /// Whether a click on the current picture requests a zoom.
    pub zoom_armed: bool,
    /// Whether the audience sees a zoomed part of the slide.
    pub zoomed: bool,
    /// Audience zoom bounds in unit coordinates over the current picture.
    pub zoom_frame: Option<craft::behavior::kurbo::Rect>,
    /// The frame shown to the audience.
    pub current: PreviewPic<'a>,
    /// The whole next slide, its pending state, or the end of the show.
    pub next: NextPic<'a>,
    /// Pictures for this presenter's All slides grid.
    /// Whether the show and this view are on two displays they can exchange.
    pub swappable: bool,
    pub slides: GridSource<'a>,
    /// The pen is on: the presenter draws on the current slide here, and it shows to the audience.
    pub pen: bool,
    /// The laser pointer is on: it follows the presenter's pointer over the current slide.
    pub laser: bool,
    /// This slide's ink, each stroke in unit picture coordinates.
    pub ink: Vec<Vec<egui::Pos2>>,
    /// Where the presenter points on the current slide, in unit picture coordinates.
    pub pointer: Option<egui::Pos2>,
    /// The deck's pen colour.
    pub pen_color: egui::Color32,
    /// The deck's laser colour.
    pub laser_color: egui::Color32,
    /// Where the current slide is in its stack ([`deckcraft_model::detail_stack`]): its main
    /// slide, its place under it (0: the main slide) and how many detail slides there are.
    pub stack: (usize, usize, usize),
}

/// Shows presenter pictures, notes and controls.
pub fn presenter_body(ui: &mut egui::Ui, _cx: &mut BodyCx<'_>, model: &PresenterModel<'_>, out: &mut Vec<Command>) {
    Stack::new()
        .id_salt("presenter-body")
        .fill()
        .command_scope(ShowCommands::SCOPE)
        .theme(ThemeScope::new().mode(Mode::Dark))
        // The show's dark surface, as the audience letterbox and All slides sheet, so the pictures stand out.
        .surface(SurfaceKind::Canvas)
        .pad(Pad::Roomy)
        .gap(Gap::Stack)
        .show(ui, |ui, cx| {
            for (command, checked, title) in [
                (ShowCommands::Black, model.blank == Some(Blank::Black), "Black"),
                (ShowCommands::White, model.blank == Some(Blank::White), "White"),
                (ShowCommands::Grid, model.grid, "All slides"),
                (ShowCommands::Zoom, model.zoom_armed || model.zoomed, "Zoom"),
                (ShowCommands::Timer, model.paused, if model.paused { "Resume" } else { "Pause" }),
                (ShowCommands::Pen, model.pen, "Pen"),
                (ShowCommands::Laser, model.laser, "Laser pointer"),
            ] {
                let title = cx.env.resolve(&Word::plain(tl!(title)).into());
                cx.publish(command, CommandState::new().checked(checked).title(title.as_str()));
            }
            // Along the top: the timer with its pause and reset, the clock; at the end, Swap screens and End Show.
            Row::new().fill_width().align(RowAlign::SpaceBetween).show(ui, |ui, _| {
                Row::new().gap(Gap::Item).show(ui, |ui, cx| {
                    Text::new(crate::show::format_elapsed(model.elapsed))
                        .role(TypeRole::Heading)
                        .shade(if model.paused { Shade::Muted } else { Shade::Normal })
                        .show(ui);
                    ToggleButton::command(ShowCommands::Timer).show(ui);
                    Button::command(ShowCommands::TimerReset).label(Word::plain(tl!("Reset"))).show(ui);
                    let clock = cx.env.dates().format(DateTime::from_system(std::time::SystemTime::now(), TimeZone::Local), DateStyle::TIME);
                    Text::new(clock).shade(Shade::Muted).show(ui);
                });
                Row::new().gap(Gap::Item).show(ui, |ui, _| {
                    // With two displays: the show and this view change places.
                    if model.swappable {
                        Button::command(ShowCommands::SwapScreens).label(Word::plain(tl!("Swap screens"))).show(ui);
                    }
                    Button::command(ShowCommands::End).label(Word::plain(tl!("End Show"))).show(ui);
                });
            });
            let aspect = slide_aspect(model.aspect);
            if model.grid {
                let slides = match &model.slides {
                    GridSource::Deck { doc, thumbs, source } => GridSource::Deck { doc, thumbs, source },
                    GridSource::Pictures(pictures) => GridSource::Pictures(pictures),
                };
                if let Some(slide) = crate::show::grid::sheet(ui, slides, model.slide, aspect) {
                    out.push(Command::Goto { slide });
                }
            } else {
                pictures_and_notes(ui, model, aspect, out);
            }
            while let Some((command, _)) = cx.take_command::<ShowCommands>() {
                out.push(Command::Run { command: command.id().to_owned() });
            }
            // Plain Escape is a scope escape, not a shortcut: the window's leftover one is this window's Cancel. A
            // presenter shown as a layer over the audience is the window in front, so it reads first.
            if !craft::ui::runtime::measure::active(ui.ctx()) && with_window_intents(ui.ctx(), false, |intents| intents.take(Intent::Cancel)) {
                out.push(Command::Run { command: ShowCommands::Cancel.id().to_owned() });
            }
        });
}

/// The document aspect used for pictures before and after their pixels arrive.
pub(crate) fn slide_aspect(aspect: f32) -> f32 {
    if aspect.is_finite() && aspect > 0.0 { aspect } else { 16.0 / 9.0 }
}

fn pictures_and_notes(ui: &mut egui::Ui, model: &PresenterModel<'_>, aspect: f32, out: &mut Vec<Command>) {
    // The current slide as large as the window lets it be: its column as wide as the slide can be
    // at the window's height (less the rows above and under it), from 60% to 72% of the width.
    let window = ui.ctx().content_rect();
    let share = ((window.height() - 200.0).max(1.0) * aspect / window.width().max(1.0)).clamp(0.60, 0.72);
    use craft::behavior::ColumnWidth as W;
    const SPLITS: [&[W]; 4] =
        [&[W::fill(60.0), W::fill(40.0)], &[W::fill(64.0), W::fill(36.0)], &[W::fill(68.0), W::fill(32.0)], &[W::fill(72.0), W::fill(28.0)]];
    let columns = SPLITS[(((share - 0.60) / 0.04).round().clamp(0.0, 3.0)) as usize];
    Grid::new(columns).fill().gap(Gap::Section).cells(CellAlign::Top).show(ui, |ui, _| {
        // On the left: the current slide as large as the column lets it be, the tools under it, then
        // the way to the slides before and after.
        Stack::new().fill().gap(Gap::Item).show(ui, |ui, cx| {
            let room = ui.available_size();
            let zoom_label = cx.env.resolve(&Word::plain(tl!("Zoom")).into());
            let slide_label = cx.env.resolve(&Word::plain(tl!("Current slide")).into());
            // (The two rows of buttons under it take about this much.)
            let controls = 110.0;
            Stack::new().fill_width().room_height((room.y - controls).max(room.y * 0.5)).show(ui, |ui, _| {
                let image = match model.current {
                    PreviewPic::Shown(texture) => Some(texture),
                    PreviewPic::Pending => None,
                };
                let name = if model.zoom_armed { "Zoom" } else { "Current slide" };
                let response = Picture::painter(Word::plain(name), ThumbAspect::from_ratio(aspect), |cx, rect| {
                    if let Some(texture) = image {
                        cx.picture(texture.id, rect, texture.uv(), 0.0);
                    } else {
                        cx.surface(rect, SurfaceKind::Sunken, craft::ui::style::Corners::None);
                    }
                    cx.with_draw(|draw| {
                        let point = |p: egui::Pos2| egui::pos2(rect.min.x + p.x * rect.width(), rect.min.y + p.y * rect.height());
                        if let Some(window) = model.zoom_frame {
                            let at = |x: f64, y: f64| point(egui::pos2(x as f32, y as f32));
                            let mark = egui::Rect::from_min_max(at(window.x0, window.y0), at(window.x1, window.y1));
                            draw.stroke(&PaintShape::Rect(mark, egui::CornerRadius::ZERO), StrokeWidth::Medium, DataColor::new(egui::Color32::WHITE));
                        }
                        // The ink and the laser, as the audience sees them.
                        for stroke in &model.ink {
                            if stroke.len() > 1 {
                                draw.stroke(
                                    &PaintShape::Path(stroke.iter().map(|p| point(*p)).collect()),
                                    StrokeWidth::Medium,
                                    DataColor::new(model.pen_color),
                                );
                            }
                        }
                        if model.laser
                            && let Some(at) = model.pointer
                        {
                            draw.data_fill(&PaintShape::Circle(point(at), 5.0), DataColor::new(model.laser_color));
                        }
                        if let Some(blank) = model.blank {
                            let color = match blank {
                                Blank::Black => egui::Color32::BLACK,
                                Blank::White => egui::Color32::WHITE,
                            };
                            draw.data_fill(&PaintShape::Rect(rect, egui::CornerRadius::ZERO), DataColor::new(color));
                        }
                    });
                })
                .extent(PictureSize::Fit)
                .show(ui);
                let measuring = craft::ui::runtime::measure::active(ui.ctx());
                let unit =
                    |p: egui::Pos2| ((p.x - response.rect.min.x) / response.rect.width(), (p.y - response.rect.min.y) / response.rect.height());
                if model.zoom_armed {
                    let hit = ui.interact(response.rect, response.id.with("zoom"), egui::Sense::click());
                    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, zoom_label.as_str()));
                    if !measuring
                        && hit.clicked()
                        && let Some(point) = hit.interact_pointer_pos()
                        && response.rect.width() > 0.0
                        && response.rect.height() > 0.0
                    {
                        let (x, y) = unit(point);
                        out.push(Command::Zoom { x, y });
                    }
                } else if model.pen || model.laser {
                    // Pointing here: the laser follows, the pen draws while the button is down.
                    let hit = ui.interact(response.rect, response.id.with("point"), egui::Sense::click_and_drag());
                    hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, slide_label.as_str()));
                    if !measuring && response.rect.width() > 0.0 && response.rect.height() > 0.0 {
                        match hit.hover_pos().or_else(|| hit.interact_pointer_pos()) {
                            Some(p) => {
                                let (x, y) = unit(p);
                                out.push(Command::Point { x, y, down: hit.is_pointer_button_down_on() });
                            }
                            None if model.pointer.is_some() => out.push(Command::PointLeave),
                            None => {}
                        }
                    }
                }
            });
            // The tools for the slide: pen, laser, all slides, zoom, and covering the screen.
            Row::new().fill_width().wrap(true).gap(Gap::Item).show(ui, |ui, _| {
                for command in
                    [ShowCommands::Pen, ShowCommands::Laser, ShowCommands::Grid, ShowCommands::Zoom, ShowCommands::Black, ShowCommands::White]
                {
                    ToggleButton::command(command).show(ui);
                }
            });
            // Previous, where the show is, Next: centred under the slide.
            Row::new().fill_width().align(RowAlign::Center).gap(Gap::Section).show(ui, |ui, cx| {
                Button::command(ShowCommands::Previous).label(Word::plain("◀ Previous")).show(ui);
                let template = cx.env.resolve(&Word::plain("Slide {n} of {N}").into());
                let position =
                    WordTemplate::new(template.as_str()).fill(&[("n", &model.slide.saturating_add(1).to_string()), ("N", &model.total.to_string())]);
                Text::new(position).shade(Shade::Muted).show(ui);
                // Detail slides: how many wait under this one (↓ goes through them, → passes them by), or
                // which of them this is (← goes back up to the main slide).
                let (main, place, count) = model.stack;
                let stack = if place == 0 && count > 0 {
                    let template = cx.env.resolve(&Word::plain(tl!("↓ {n} detail slides")).into());
                    Some(WordTemplate::new(template.as_str()).fill(&[("n", &count.to_string())]))
                } else if place > 0 {
                    let template = cx.env.resolve(&Word::plain(tl!("Detail {k} of {n} · ← slide {m}")).into());
                    Some(WordTemplate::new(template.as_str()).fill(&[
                        ("k", &place.to_string()),
                        ("n", &count.to_string()),
                        ("m", &(main + 1).to_string()),
                    ]))
                } else {
                    None
                };
                if let Some(stack) = stack {
                    Text::new(stack).tone(craft::theme::variant::Tone::Accent).show(ui);
                }
                Button::command(ShowCommands::Next).label(Word::plain("Next ▶")).show(ui);
            });
        });
        // On the right: the next slide, then the notes in the rest of the height.
        Stack::new().fill().gap(Gap::Stack).show(ui, |ui, cx| {
            Text::new(Word::plain(tl!("Next"))).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
            let room = ui.available_size();
            let end = cx.env.resolve(&Word::plain(tl!("End of slide show")).into());
            Stack::new().fill_width().room_height(room.y * 0.42).show(ui, |ui, _| {
                Picture::painter(Word::plain("Next slide"), ThumbAspect::from_ratio(aspect), |cx, rect| match model.next {
                    NextPic::Shown(texture) => cx.picture(texture.id, rect, texture.uv(), 0.0),
                    NextPic::Pending | NextPic::End => {
                        cx.surface(rect, SurfaceKind::Panel, craft::ui::style::Corners::None);
                        if matches!(model.next, NextPic::End) {
                            cx.with_draw(|draw| {
                                draw.text(rect, &TextRun::new(end.as_str()).role(TypeRole::Caption).align(craft::ui::primitives::HAlign::Center));
                            });
                        }
                    }
                })
                .extent(PictureSize::Fit)
                .show(ui);
            });
            Row::new().fill_width().align(RowAlign::SpaceBetween).show(ui, |ui, _| {
                Text::new(Word::plain(tl!("Notes"))).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                Row::new().gap(Gap::Item).show(ui, |ui, _| {
                    Button::command(ShowCommands::NotesSmaller).label(Word::plain(tl!("A-"))).show(ui);
                    Text::new(format!("{:.0}", model.notes_px)).shade(Shade::Muted).show(ui);
                    Button::command(ShowCommands::NotesLarger).label(Word::plain(tl!("A+"))).show(ui);
                });
            });
            let mut notes = crate::notes::to_notes(model.notes);
            // The notes take the rest of the window's height.
            let rest = (ui.ctx().content_rect().bottom() - ui.cursor().top() - 24.0).max(120.0);
            Stack::new().fill_width().room_height(rest).show(ui, |ui, _| {
                // (Filling its room, the panel is as tall as the room, however short the notes.)
                Stack::new().fill().surface(SurfaceKind::Panel).scroll(Scroll::vertical()).show(ui, |ui, _| {
                    craft::text::ui::notes::NotesEditor::new(Word::plain(tl!("Notes")), &mut notes)
                        .read_only(true)
                        .zoom(model.notes_px / 12.0)
                        .show(ui);
                });
            });
        });
    });
}
