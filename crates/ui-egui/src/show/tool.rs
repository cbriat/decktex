use super::commands::{ShowCommands, ShowWindow, run_command};
use super::media::{Pick, Under, media_hit, shapes_under_pointer};
use super::{Blank, Click, LinkJump, Show, ShowZoomInputs};
use craft::behavior::kurbo::{Point, Size};
use craft::behavior::{CancelReason, Cursor, CursorIcon, PointerButton};
use craft::keymap::Mods;
use craft::ui::canvas::{CanvasTool, NavigationOptions, ToolAction, ToolContext, ToolKey, ToolPath, ToolPointer, TurnAxis, wheel_turn};
use craft::ui::primitives::{DataStrokeWidth, DataWidth, Draw, HAlign, PaintShape, TextRun, Wrap};
use craft::ui::style::{DataColor, Ink, StateSet, TypeRole};
use deckcraft_anim::ShowAction;
use deckcraft_model::Presentation;
use egui::{Color32, CornerRadius, Rect, pos2, vec2};
use std::sync::Arc;

craft::ui::words! {
    /// Translated hints painted over the audience canvas.
    struct ShowWords {
        /// The pending magnifier's instruction.
        zoom: plain = "Click the slide to zoom in. Esc cancels.";
        /// The prefix of the pending slide-number hint.
        goto: plain = "Go to slide";
        /// The rehearsal readout: the time on this slide and since the show began.
        rehearse: plain = "Slide {slide}   Total {total}";
        /// The readout while narration is recorded: the times and the microphone's level as a bar.
        recording: plain = "● Recording   Slide {slide}   Total {total}   {level}";
        /// The pointer tool's accessible name.
        tool: plain = "Slide show";
        /// The list of the show's keys (`?`).
        help: plain = "Keys in the slide show\n\nNext: Space, ↓, Page Down, N or a click\nPrevious: ↑, Page Up, P or Backspace\nNext main slide, past detail slides: →\nBack to the main slide: ←\nFirst or last slide: Home or End\nGo to a slide: its number, then Enter\nAll slides: G\nZoom: Z, then click the slide (Esc to go back)\nPen: Cmd/Ctrl+P   Laser: Cmd/Ctrl+L   Arrow: Cmd/Ctrl+A   Erase ink: E\nBlack or white screen: B or W\nPresenter timer: T pauses, R resets\nEnd the show: Esc\n\nThis list: ? (any key closes it)";
    }
}

/// The audience pointer tool, rebuilt from the current pass's show and document.
pub(crate) struct ShowTool<'a> {
    /// Playback state shared with show commands.
    pub show: &'a mut Show,
    /// Document whose slide the canvas displays.
    pub doc: &'a Arc<Presentation>,
    /// This pass's animated hit targets, also used by the pointer cursor.
    pub under: Option<Under>,
    /// Actions the page applies after pointer dispatch.
    pub out: &'a mut Out,
}

/// Actions and the keep-show decision produced by one audience pass.
pub(crate) struct Out {
    /// Whether the show should remain open.
    pub keep: bool,
    /// Navigation actions awaiting the page's clock and media handling.
    pub actions: Vec<ShowAction>,
}

impl ShowTool<'_> {
    fn time(&self, cx: &ToolContext<'_>) -> f64 {
        self.show.clock(cx.time)
    }

    fn on_slide(&self) -> bool {
        !self.show.grid
            && !self.show.pen
            && !self.show.laser
            && !self.show.ended
            && self.show.blank.is_none()
            && !self.show.zoomed
            && !self.show.zoom_arm
    }

    fn slide_point(&self, at: Point) -> bool {
        at.x >= 0.0 && at.y >= 0.0 && at.x <= self.doc.slide_size.width && at.y <= self.doc.slide_size.height
    }

    fn hit(&mut self, pointer: &ToolPointer, cx: &ToolContext<'_>) {
        let at = self.show.view.to_doc(pointer.pos);
        let now = self.time(cx);
        self.under = if self.on_slide() { shapes_under_pointer(self.show, self.doc, at, now) } else { None };
    }

    fn next(&mut self, now: f64) {
        if self.show.ended {
            self.out.keep = false;
        } else if self.show.finish_transition(now) {
            // The wheel only finishes the slide's transition while it plays (#2084).
        } else {
            self.out.actions.push(self.show.state.next(self.doc));
        }
    }

    fn previous(&mut self) {
        self.show.ended = false;
        self.out.actions.push(self.show.state.prev(self.doc));
    }
}

impl CanvasTool for ShowTool<'_> {
    fn each_pass(&mut self, cx: &mut ToolContext<'_>) {
        let now = self.time(cx);
        // Only a move or entry event is movement: hover, a press-only rehover and key or modifier stir are not.
        if cx.pointer_moved() {
            self.show.last_move = now;
        }
        let Some(space) = cx.space() else { return };
        let scheme = space.zoom_scheme();
        self.show.view = space.view;
        self.show.view.rect = cx.rect;
        self.show.update_zoomed(space.pixels_per_point, &scheme);
        if !self.show.zoomed {
            let inputs = ShowZoomInputs {
                size: Size::new(self.doc.slide_size.width, self.doc.slide_size.height),
                pixels_per_point: space.pixels_per_point,
                scheme: &scheme,
            };
            // Restoring fit must not cancel a pending placement click.
            let armed = self.show.zoom_arm;
            self.show.dismiss_zoom(&inputs);
            self.show.zoom_arm = armed;
            cx.set_view(self.show.view);
        }
        if !self.show.zoomed
            && !self.show.pen
            && !self.show.grid
            && !self.show.wheel_taken
            && let Some(wheel) = space.wheel()
            && !wheel.zooms
        {
            let along = if wheel.gathered.x.abs() > wheel.gathered.y.abs() { wheel.scroll.x } else { wheel.scroll.y };
            let forward = along < 0.0;
            let notch = f64::from(NavigationOptions::default().wheel_line);
            if let Some(next) = wheel_turn(&wheel, Some(forward), notch, TurnAxis::Stronger) {
                if next {
                    let now = self.time(cx);
                    self.next(now);
                } else {
                    self.previous();
                }
            }
        }
        if let Some(pointer) = cx.pointer {
            self.hit(&pointer, cx);
        } else {
            self.under = None;
        }
        if self.show.hold.is_none() && (self.show.state.playing || self.show.state.trigger_playing() || self.show.trans.is_some()) {
            cx.request_repaint();
        }
    }

    fn takes(&self, button: PointerButton, _mods: Mods) -> bool {
        matches!(button, PointerButton::Primary | PointerButton::Secondary)
    }

    fn press(&mut self, pointer: &ToolPointer, cx: &mut ToolContext<'_>) -> ToolAction {
        if self.show.grid {
            return ToolAction::Ignored;
        }
        if self.show.pen && pointer.button == PointerButton::Primary {
            let at = self.show.view.to_doc(pointer.pos);
            if !self.slide_point(at) {
                return ToolAction::Ignored;
            }
            self.show.strokes.push(vec![at]);
            cx.request_repaint();
        }
        ToolAction::Claimed
    }

    fn drag(&mut self, pointer: &ToolPointer, cx: &mut ToolContext<'_>) {
        if !self.show.pen || pointer.button != PointerButton::Primary {
            return;
        }
        let at = self.show.view.to_doc(pointer.pos);
        if self.slide_point(at)
            && let Some(stroke) = self.show.strokes.last_mut()
            && stroke.last() != Some(&at)
        {
            stroke.push(at);
            cx.request_repaint();
        }
    }

    fn release(&mut self, pointer: &ToolPointer, cx: &mut ToolContext<'_>) {
        if self.show.grid {
            return;
        }
        if pointer.button == PointerButton::Secondary {
            if !self.show.ended && !self.show.zoomed && !self.show.zoom_arm {
                self.previous();
            }
            return;
        }
        if pointer.button != PointerButton::Primary {
            return;
        }
        if self.show.pen {
            // A press without movement leaves no ink geometry behind.
            if self.show.strokes.last().is_some_and(|stroke| stroke.len() < 2) {
                self.show.strokes.pop();
            }
            return;
        }
        // PLAN: plan error: ToolContext needs the release-click verdict from ToolHost::phase's PressPhase::Release to suppress actions after a drag (canvas-w4).
        let now = self.time(cx);
        let at = self.show.view.to_doc(pointer.pos);
        self.hit(pointer, cx);
        // Canvas controls own their initiating presses before the background tool. Media shape
        // clicks are independent of the visibility of their playback controls.
        if self.show.help {
            // The list of keys is up: a click closes it.
            self.show.help = false;
        } else if self.on_slide()
            && let Some((id, _)) = media_hit(self.doc, self.show, at)
        {
            self.show.media_cues.push((id, "pause".into()));
        } else if let Some(Pick::Text(link)) = self.under.as_ref().and_then(|under| under.pick.clone()) {
            match self.show.state.follow_link(self.doc, &link, self.show.last_viewed) {
                LinkJump::Show(action) => self.out.actions.push(action),
                LinkJump::Open(url) => cx.open_url(url),
                LinkJump::Exit => self.out.keep = false,
                LinkJump::None => {}
            }
        } else if self.show.zoom_arm {
            if self.slide_point(at)
                && let Some(space) = cx.space()
            {
                let scheme = space.zoom_scheme();
                self.show.zoom_at(
                    at,
                    &ShowZoomInputs {
                        size: Size::new(self.doc.slide_size.width, self.doc.slide_size.height),
                        pixels_per_point: space.pixels_per_point,
                        scheme: &scheme,
                    },
                );
                cx.set_view(self.show.view);
            }
        } else if self.show.zoomed {
            if let Some(space) = cx.space() {
                let scheme = space.zoom_scheme();
                self.show.dismiss_zoom(&ShowZoomInputs {
                    size: Size::new(self.doc.slide_size.width, self.doc.slide_size.height),
                    pixels_per_point: space.pixels_per_point,
                    scheme: &scheme,
                });
                cx.set_view(self.show.view);
            }
        } else if let Some(Pick::Enlarge(rect)) = self.under.as_ref().and_then(|under| under.pick.clone()) {
            // A figure seen up close: the show zooms onto it; the next click or Esc goes back.
            if let Some(space) = cx.space() {
                let scheme = space.zoom_scheme();
                self.show.enlarge(
                    rect,
                    &ShowZoomInputs {
                        size: Size::new(self.doc.slide_size.width, self.doc.slide_size.height),
                        pixels_per_point: space.pixels_per_point,
                        scheme: &scheme,
                    },
                );
                cx.set_view(self.show.view);
            }
        } else if self.show.ended {
            self.out.keep = false;
        } else if self.show.blank.is_some() {
            self.show.blank = None;
        } else if self.show.finish_transition(now) {
            // The click only finishes the slide's transition (#2084).
        } else {
            let none = Under::default();
            match self.show.click_slide(self.doc, self.under.as_ref().unwrap_or(&none), now) {
                Click::Show(action) => self.out.actions.push(action),
                Click::Open(url) => cx.open_url(url),
                Click::Exit => self.out.keep = false,
                Click::Animated | Click::None => {}
            }
        }
        cx.request_repaint();
    }

    fn cancel(&mut self, _reason: CancelReason, cx: &mut ToolContext<'_>) {
        if self.show.pen && cx.pointer.is_some_and(|pointer| pointer.button == PointerButton::Primary) {
            self.show.strokes.pop();
            cx.request_repaint();
        }
    }

    /// The canvas routes the arrows to its tool, not to the scope's shortcuts: they run the show commands
    /// that bind them. Enter, Escape and the deletes stay with the show scope.
    fn key(&mut self, key: &ToolKey, cx: &mut ToolContext<'_>) -> bool {
        let command = match key {
            // → and ← pass detail slides by (the main-slide moves); ↓ and ↑ go through every slide.
            ToolKey::Nudge { direction, mods, .. } if mods.is_none() => {
                if direction.x > 0.0 {
                    ShowCommands::NextMain
                } else if direction.x < 0.0 {
                    ShowCommands::PreviousMain
                } else if direction.y > 0.0 {
                    ShowCommands::Next
                } else {
                    ShowCommands::Previous
                }
            }
            _ => return false,
        };
        let Some(space) = cx.space() else { return false };
        let scheme = space.zoom_scheme();
        let zoom = ShowZoomInputs {
            size: Size::new(self.doc.slide_size.width, self.doc.slide_size.height),
            pixels_per_point: space.pixels_per_point,
            scheme: &scheme,
        };
        let now = self.time(cx);
        self.out.keep &= run_command(self.show, self.doc, now, command, ShowWindow::Audience, &zoom);
        cx.request_repaint();
        true
    }

    fn takes_every_move(&self) -> bool {
        self.show.pen
    }

    fn autoscrolls(&self) -> bool {
        false
    }

    fn cursor(&self, _: &ToolContext<'_>) -> Cursor {
        let icon = if self.show.pen || self.show.zoom_arm || self.show.grid {
            CursorIcon::Crosshair
        } else if self.show.laser {
            CursorIcon::None
        } else if self.under.as_ref().is_some_and(|under| matches!(under.pick, Some(Pick::Enlarge(_)))) && !self.show.zoomed {
            CursorIcon::ZoomIn
        } else if self.under.as_ref().is_some_and(|under| under.pick.as_ref().is_some_and(|pick| !matches!(pick, Pick::Enlarge(_)))) {
            CursorIcon::PointingHand
        } else {
            CursorIcon::Default
        };
        icon.into()
    }

    fn paint(&self, draw: &Draw<'_>, cx: &ToolContext<'_>) {
        let words = cx.words::<ShowWords>();
        if let Some(blank) = self.show.blank {
            let color = match blank {
                Blank::Black => Color32::BLACK,
                Blank::White => Color32::WHITE,
            };
            draw.data_fill(&PaintShape::Rect(cx.rect, CornerRadius::ZERO), DataColor::new(color));
        }
        let ink = DataColor::new(data_color(self.doc.show.pen_color));
        for stroke in &self.show.strokes {
            if stroke.len() > 1 {
                let points = stroke.iter().map(|at| self.show.view.to_screen(*at)).collect();
                draw.stroke(&PaintShape::Path(points), DataStrokeWidth::Data(DataWidth::points(INK_WIDTH)), ink);
            }
        }
        // The laser where the presenter points: from Presenter View when they point there, else here.
        let laser_at = self.show.remote_pointer().map(|at| self.show.view.to_screen(at)).or(cx.pointer.map(|pointer| pointer.pos));
        if self.show.laser
            && !self.show.ended
            && let Some(at) = laser_at
        {
            let color = data_color(self.doc.show.laser_color);
            draw.data_fill(
                &PaintShape::Circle(at, LASER_HALO_RADIUS),
                DataColor::new(Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), LASER_HALO_ALPHA)),
            );
            draw.data_fill(&PaintShape::Circle(at, LASER_DOT_RADIUS), DataColor::new(color));
        }
        // A slide with detail slides under it (or more of them below this one): a small, quiet ↓ at
        // the corner of the slide, when the presenter asked for it.
        let (_, place, count) = deckcraft_model::detail_stack(self.doc, self.show.state.slide);
        if self.show.detail_marks
            && place < count
            && !self.show.ended
            && self.show.blank.is_none()
            && !self.show.grid
            && let Some(style) = cx.style()
        {
            let picture = self.picture_rect(cx);
            let side = (picture.height() * 0.045).clamp(14.0, 40.0);
            let mark = Rect::from_min_size(picture.right_bottom() - vec2(side * 1.6, side * 1.6), vec2(side, side));
            draw.surface_look(mark, &style.over_picture_surface(), &StateSet::default());
            let arrow = TextRun::new("↓").role(TypeRole::BodyLarge).align(HAlign::Center).color(style.ink(Ink::OnDark));
            draw.text(mark, &arrow);
        }
        if self.show.zoom_arm && !self.show.grid {
            hint(draw, cx, words.zoom.as_str(), HintPlace::Top);
        }
        if self.show.help && !self.show.grid {
            hint(draw, cx, words.help.as_str(), HintPlace::Center);
        }
        if !self.show.goto.is_empty() {
            hint(draw, cx, &format!("{} {}", words.goto.as_str(), self.show.goto), HintPlace::LowerStart(self.picture_rect(cx)));
        }
        if self.show.rehearse && !self.show.ended {
            let now = self.time(cx);
            let template = if self.show.record { words.recording.as_str() } else { words.rehearse.as_str() };
            let text = template
                .replace("{level}", &level_bar(self.show.mic_level))
                .replace("{slide}", &tenths(now - self.show.slide_start))
                .replace("{total}", &seconds(now - self.show.show_start));
            hint(draw, cx, &text, HintPlace::TopStart);
        }
    }

    fn command_form(&self) -> ToolPath {
        if self.show.pen {
            ToolPath::Freehand("slide show ink has no keyboard equivalent; Erase ink clears it")
        } else {
            ToolPath::Command("show commands")
        }
    }

    fn access(&self, cx: &ToolContext<'_>) -> Option<craft::ui::canvas::ToolAccess> {
        Some(craft::ui::canvas::ToolAccess::new(cx.words::<ShowWords>().tool.as_str()))
    }
}

/// A microphone level (0 to 1) as a bar of ten marks, filled as far as the sound reaches: speech
/// fills about half. The scale is the level's square root, as loudness is heard.
fn level_bar(level: f32) -> String {
    let filled = (level.clamp(0.0, 1.0).sqrt() * 10.0).round() as usize;
    (0..10).map(|k| if k < filled { '■' } else { '□' }).collect()
}

/// The pen's stroke width in points, as the production show draws it.
const INK_WIDTH: f32 = 3.0;

/// The laser's translucent halo radius in points, as the production show draws it.
const LASER_HALO_RADIUS: f32 = 16.0;

/// The laser's opaque core radius in points, as the production show draws it.
const LASER_DOT_RADIUS: f32 = 5.5;

/// The laser halo's alpha, as the production show draws it.
const LASER_HALO_ALPHA: u8 = 70;

/// The document's pen or laser colour as an egui colour.
fn data_color(c: deckcraft_color::Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

impl ShowTool<'_> {
    /// The slide picture on screen, within the canvas.
    fn picture_rect(&self, cx: &ToolContext<'_>) -> Rect {
        let size = self.doc.slide_size;
        Rect::from_two_pos(self.show.view.to_screen(Point::ZERO), self.show.view.to_screen(Point::new(size.width, size.height))).intersect(cx.rect)
    }
}

/// Where a hint pill stands.
#[derive(Clone, Copy)]
enum HintPlace {
    /// Centred along the top of the canvas.
    Top,
    /// At the top start corner of the canvas.
    TopStart,
    /// At the lower start corner of the picture.
    LowerStart(Rect),
    /// In the middle of the canvas.
    Center,
}

/// Paints `text` on the over-picture pill at `place`.
fn hint(draw: &Draw<'_>, cx: &ToolContext<'_>, text: &str, place: HintPlace) {
    let Some(style) = cx.style() else { return };
    let pad = style.tokens.space.pad.control;
    let gap = style.tokens.space.gap.section;
    let align = if matches!(place, HintPlace::Top) { HAlign::Center } else { HAlign::Start };
    let run = TextRun::new(text).role(TypeRole::BodyLarge).align(align).wrap(Wrap::Wrap).color(style.ink(Ink::OnDark));
    let room = match place {
        HintPlace::LowerStart(picture) => picture,
        HintPlace::Top | HintPlace::TopStart | HintPlace::Center => cx.rect,
    }
    .shrink(gap);
    let layout = draw.layout(&run, (room.width() - 2.0 * pad).max(0.0));
    let size = (layout.size() + vec2(2.0 * pad, 2.0 * pad)).min(room.size().max(egui::Vec2::ZERO));
    let min = match place {
        HintPlace::Top => pos2(room.center().x - size.x / 2.0, room.top()),
        HintPlace::TopStart => room.min,
        HintPlace::LowerStart(_) => pos2(room.left(), room.bottom() - size.y),
        HintPlace::Center => room.center() - size / 2.0,
    };
    let rect = Rect::from_min_size(min, size);
    draw.surface_look(rect, &style.over_picture_surface(), &StateSet::default());
    draw.clipped(rect, |draw| {
        draw.text(rect.shrink(pad), &run);
    });
}

/// `01:05.0`: minutes and seconds to the tenth.
fn tenths(seconds: f64) -> String {
    let tenths = (seconds.max(0.0) * 10.0).floor() as u64;
    format!("{:02}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// `01:05`: minutes and whole seconds.
fn seconds(seconds: f64) -> String {
    let whole = seconds.max(0.0).floor() as u64;
    format!("{:02}:{:02}", whole / 60, whole % 60)
}
