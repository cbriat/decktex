//! The app's icon: DeckTeX's deck of slides by default, or one of the others Settings ▸ App icon
//! offers. The running app shows the chosen icon: on Windows and Linux its window and taskbar icon
//! change at once; on macOS the Dock takes the icon a launch sets, so the choice shows from the
//! next start. The installed app keeps the default icon (Finder, Launchpad, the Windows `.exe`).

use std::sync::Arc;

/// The default icon's key.
pub const DEFAULT: &str = "deck";

/// The icons offered: key and English label.
pub const ICONS: [(&str, &str); 4] = [("deck", "Deck of slides"), ("screen", "Screen"), ("slide", "Beamer slide"), ("play", "Logo and play button")];

/// `key` when it names an icon.
pub fn normalize(key: &str) -> Option<&'static str> {
    ICONS.iter().map(|(k, _)| *k).find(|k| k.eq_ignore_ascii_case(key.trim()))
}

/// The icon `key` (the default for any other) as a 512 px PNG.
pub fn png(key: &str) -> &'static [u8] {
    match normalize(key) {
        Some("screen") => include_bytes!("../../../assets/app-icon/decktex/screen-512.png"),
        Some("slide") => include_bytes!("../../../assets/app-icon/decktex/slide-512.png"),
        Some("play") => include_bytes!("../../../assets/app-icon/decktex/play-512.png"),
        _ => include_bytes!("../../../assets/app-icon/decktex/deck-512.png"),
    }
}

/// The icon `key` as a window icon.
pub fn icon_data(key: &str) -> Option<egui::IconData> {
    let image = deckcraft_render::decode_image(png(key))?;
    let (width, height) = image.dimensions();
    Some(egui::IconData { rgba: image.into_raw(), width, height })
}

/// Shows icon `key` as the running app's window icon.
pub fn apply(ctx: &egui::Context, key: &str) {
    if let Some(icon) = icon_data(key) {
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Icon(Some(Arc::new(icon))));
    }
}

/// The icon chosen in the settings file `config.toml` of settings folder `dir` (its `[ui]`
/// `appIcon`), read before the window opens so the launch shows it; the default when the file, the
/// key or its value is missing or not an icon.
pub fn saved(dir: Option<&std::path::Path>) -> &'static str {
    let text = dir.and_then(|d| std::fs::read_to_string(d.join("config.toml")).ok()).unwrap_or_default();
    let mut in_ui = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_ui = line == "[ui]";
        } else if in_ui && let Some(value) = line.strip_prefix("appIcon").map(str::trim_start).and_then(|v| v.strip_prefix('=')) {
            return normalize(value.trim().trim_matches('"')).unwrap_or(DEFAULT);
        }
    }
    DEFAULT
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_icon_decodes_and_a_saved_choice_is_read_back() {
        for (key, _) in super::ICONS {
            let icon = super::icon_data(key).expect(key);
            assert_eq!(icon.width, icon.height, "{key} is square");
            assert_ne!(super::png(key), super::png(if key == "deck" { "play" } else { "deck" }), "{key} is its own icon");
        }
        let dir = std::env::temp_dir().join(format!("decktex-icon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.toml"), "schema_version = 1\n[prefs]\nappIcon = \"play\"\n[ui]\ntab = \"Home\"\nappIcon = \"slide\"\n")
            .unwrap();
        assert_eq!(super::saved(Some(&dir)), "slide", "the [ui] one, not another section's");
        std::fs::write(dir.join("config.toml"), "[ui]\nappIcon = \"nonsense\"\n").unwrap();
        assert_eq!(super::saved(Some(&dir)), super::DEFAULT);
        assert_eq!(super::saved(None), super::DEFAULT);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_chosen_icon_reaches_the_window_and_a_wrong_one_is_refused() {
        use serde_json::json;
        let mut h = crate::test_harness::harness(deckcraft_engine::Session::with_new(), crate::Services::default());
        h.run_steps(2);
        assert_eq!(h.state().shown_icon.as_deref(), Some(super::DEFAULT), "the default icon at start");
        let reply = h.state_mut().run("app.icon", json!({"icon": "play"})).unwrap();
        assert_eq!(reply["icon"], "play");
        h.run_steps(2);
        assert_eq!(h.state().shown_icon.as_deref(), Some("play"), "sent to the window");
        assert!(h.state_mut().run("app.icon", json!({"icon": "nonsense"})).is_err());
        assert_eq!(h.state().ui.app_icon, "play", "a refused name changes nothing");
    }
}
