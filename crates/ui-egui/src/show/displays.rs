//! Where the show and Presenter View go when two displays or more are connected: Presenter View on
//! the display the presenter was working on, the show full screen on another (the largest), and
//! the two exchanged on request. The main window goes back where it was when the show ends.
//!
//! A window in full screen cannot be moved (macOS keeps it on its own space), so the show first
//! shows as a window ([`Displays::moving`]), is moved onto its display, and goes full screen
//! there. A move is sent again each pass until the window reports itself on the display, or
//! until [`SETTLE_SECS`] pass (a platform that ignores the move keeps the window where it is).

use craft::behavior::Monitor;
use craft::ui::runtime::windows::WindowHost;

/// How long a window is moved before the show gives up and goes on where it is, in seconds.
pub(crate) const SETTLE_SECS: f64 = 2.5;

/// How often a move that has not arrived is sent again, in seconds.
pub(crate) const RETRY_SECS: f64 = 0.1;

/// The two displays of a show with Presenter View, and the moves under way.
#[derive(Clone, Debug)]
pub(crate) struct Displays {
    /// Where the show goes full screen.
    pub(crate) audience: Monitor,
    /// Where Presenter View goes.
    pub(crate) presenter: Monitor,
    /// The main window's outer rect, in points, before the show moved it.
    pub(crate) restore: Option<egui::Rect>,
    /// Until when the main window is being moved to the audience display.
    moving_until: Option<f64>,
    /// Until when the Presenter View window is being moved to its display.
    placing_until: Option<f64>,
    /// The frame clock of the last pass that moved a window (the show's own clock can be held).
    seen: f64,
}

/// The displays for a show with Presenter View: the presenter keeps `current` (the display the
/// main window is on, else the first listed), the audience gets the largest of the others. `None`
/// with fewer than two displays.
pub(crate) fn choose(monitors: &[Monitor], current: Option<&Monitor>) -> Option<(Monitor, Monitor)> {
    if monitors.len() < 2 {
        return None;
    }
    let presenter = current.and_then(|c| monitors.iter().find(|m| m.key == c.key)).or(monitors.first())?.clone();
    let audience = monitors.iter().filter(|m| m.key != presenter.key).max_by_key(|m| u64::from(m.size_px[0]) * u64::from(m.size_px[1]))?.clone();
    Some((audience, presenter))
}

/// The part of `m` a window may take (its work area where the platform tells), in the points of a
/// window whose scale is `scale`.
pub(crate) fn room(m: &Monitor, scale: f32) -> egui::Rect {
    let px = match m.work_px {
        Some(([x, y], [w, h])) => egui::Rect::from_min_size(egui::pos2(x as f32, y as f32), egui::vec2(w as f32, h as f32)),
        None => m.rect_px(),
    };
    let scale = scale.max(f32::EPSILON);
    egui::Rect::from_min_max((px.min.to_vec2() / scale).to_pos2(), (px.max.to_vec2() / scale).to_pos2())
}

/// Sends `viewport` to `target` while `until` runs and it is not there yet; `true` while the move
/// is under way.
fn place(host: &WindowHost, viewport: egui::ViewportId, target: &Monitor, until: &mut Option<f64>, now: f64) -> bool {
    let Some(deadline) = *until else { return false };
    let arrived = host.monitor_of(viewport).is_some_and(|m| m.key == target.key);
    if arrived || now >= deadline {
        *until = None;
        return false;
    }
    // macOS places windows in the desktop's points, and lists each display in its own pixels
    // (its points times its own scale): the target's own scale gives back its points. Elsewhere
    // the desktop is one space of pixels, in the points of the window's current scale.
    let scale = if cfg!(target_os = "macos") { target.scale } else { host.facts(viewport).and_then(|f| f.scale).unwrap_or(target.scale) };
    host.set_outer(viewport, room(target, scale));
    true
}

impl Displays {
    /// The show on `audience`, Presenter View on `presenter`; the main window, now at `restore`,
    /// starts moving at `now`.
    pub(crate) fn new(audience: Monitor, presenter: Monitor, restore: Option<egui::Rect>, now: f64) -> Self {
        let until = Some(now + SETTLE_SECS);
        Displays { audience, presenter, restore, moving_until: until, placing_until: until, seen: now }
    }

    /// The frame clock of the last pass that moved a window.
    pub(crate) fn seen(&self) -> f64 {
        self.seen
    }

    /// Whether the main window is still on its way to the audience display (it shows as a window
    /// until it is there).
    pub(crate) fn moving(&self) -> bool {
        self.moving_until.is_some()
    }

    /// Exchanges the displays: both windows move again, from the next pass.
    pub(crate) fn swap(&mut self) {
        std::mem::swap(&mut self.audience, &mut self.presenter);
        self.moving_until = Some(self.seen + SETTLE_SECS);
        self.placing_until = Some(self.seen + SETTLE_SECS);
    }

    /// Moves the main window (`viewport`) towards the audience display; `true` while it moves.
    pub(crate) fn move_show(&mut self, host: &WindowHost, viewport: egui::ViewportId, now: f64) -> bool {
        self.seen = now;
        place(host, viewport, &self.audience, &mut self.moving_until, now)
    }

    /// Moves the Presenter View window towards its display, once the show is in place; `true`
    /// while it moves.
    pub(crate) fn move_presenter(&mut self, host: &WindowHost, viewport: egui::ViewportId, now: f64) -> bool {
        if self.moving() {
            return true;
        }
        place(host, viewport, &self.presenter, &mut self.placing_until, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::behavior::MonitorKey;

    fn monitor(name: &str, x: i32, w: u32, h: u32) -> Monitor {
        Monitor::new(MonitorKey::new(name, [w, h]), [x, 0], [w, h], 1.0)
    }

    #[test]
    fn the_presenter_keeps_their_display_and_the_show_takes_the_largest_other() {
        let laptop = monitor("Laptop", 0, 1440, 900);
        let small = monitor("Small", 1440, 1024, 768);
        let projector = monitor("Projector", 2464, 1920, 1080);
        let all = [laptop.clone(), small, projector.clone()];
        let (audience, presenter) = choose(&all, Some(&laptop)).unwrap();
        assert_eq!((audience.key, presenter.key.clone()), (projector.key.clone(), laptop.key.clone()));
        // Working on the projector: the presenter stays there, the show goes to the laptop's display.
        let (audience, presenter) = choose(&all, Some(&projector)).unwrap();
        assert_eq!(presenter.key, projector.key);
        assert_ne!(audience.key, projector.key);
        assert!(choose(&[laptop], None).is_none(), "one display: no placement");
    }

    #[test]
    fn swapping_exchanges_the_displays_and_moves_both_windows_again() {
        let (a, b) = (monitor("A", 0, 1440, 900), monitor("B", 1440, 1920, 1080));
        let mut d = Displays::new(b.clone(), a.clone(), None, 0.0);
        d.moving_until = None;
        assert!(!d.moving());
        d.swap();
        assert_eq!((d.audience.key.clone(), d.presenter.key.clone()), (a.key, b.key));
        assert!(d.moving(), "the show leaves full screen to move");
    }

    #[test]
    fn the_room_is_the_work_area_in_window_points() {
        let m = monitor("Retina", 0, 2880, 1800).with_work_px([0, 50], [2880, 1700]);
        let r = room(&m, 2.0);
        assert!(r.min.y > 0.0 && r.width() < 2880.0 && (r.width() - 1440.0).abs() < 0.01);
    }
}
