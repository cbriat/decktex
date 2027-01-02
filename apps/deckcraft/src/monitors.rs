//! The displays connected, for the slide show's placement: the show on one display, Presenter
//! View on another ([`deckcraft_ui_egui`]'s show). The window system the shared libraries supply
//! lists none on macOS and Windows, so the show never knew there was a second display: Presenter
//! View opened behind the show, on the same display.
//!
//! On macOS the list is read from Core Graphics each time it is asked for (a projector plugged
//! in after launch counts), each display in its own pixels: its area in the desktop's points
//! times its own scale. On Windows the displays winit lists at start-up are used.

use std::sync::Arc;

use craft::window::system::WindowSystem;

/// The window system the app installs: the platform's, with the displays listed.
#[cfg(target_os = "macos")]
pub fn window_system(_cc: &eframe::CreationContext<'_>) -> Arc<dyn WindowSystem> {
    Arc::new(mac::Displays)
}

/// The window system the app installs: the platform's, with the displays winit lists.
#[cfg(windows)]
pub fn window_system(cc: &eframe::CreationContext<'_>) -> Arc<dyn WindowSystem> {
    craft::ui::shell::embed::listed_monitors(cc)
}

#[cfg(target_os = "macos")]
mod mac {
    use craft::behavior::{Monitor, MonitorKey};
    use craft::window::system::{HeldButtons, SystemWindows, WindowSystem};

    /// The platform's services, with Core Graphics' active displays as the monitors.
    pub struct Displays;

    impl WindowSystem for Displays {
        fn desktop_pointer(&self) -> Option<[f32; 2]> {
            SystemWindows.desktop_pointer()
        }

        fn buttons_held(&self) -> Option<HeldButtons> {
            SystemWindows.buttons_held()
        }

        fn discard_marked_text(&self) -> bool {
            SystemWindows.discard_marked_text()
        }

        fn command_held(&self) -> Option<bool> {
            SystemWindows.command_held()
        }

        fn warp_pointer(&self, to: [f32; 2]) -> bool {
            SystemWindows.warp_pointer(to)
        }

        fn monitors(&self) -> Vec<Monitor> {
            use core_graphics::display::CGDisplay;
            CGDisplay::active_displays()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|id| {
                    let display = CGDisplay::new(id);
                    let b = display.bounds();
                    if !(b.size.width > 0.0 && b.size.height > 0.0) {
                        return None;
                    }
                    // Its backing scale: pixels across over points across (2 on a Retina display).
                    let scale = (display.pixels_wide() as f64 / b.size.width).max(1.0);
                    let px = |v: f64| (v * scale).round();
                    let size_px = [px(b.size.width) as u32, px(b.size.height) as u32];
                    // (A mirrored display is listed once, by the display it mirrors.)
                    if display.mirrors_display() != 0 {
                        return None;
                    }
                    Some(Monitor::new(
                        MonitorKey::new(format!("Display {id}"), size_px),
                        [px(b.origin.x) as i32, px(b.origin.y) as i32],
                        size_px,
                        scale as f32,
                    ))
                })
                .collect()
        }
    }
}
