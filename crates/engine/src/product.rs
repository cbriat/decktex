//! DeckTeX's own name and version, beside DeckCraft's (the workspace version, which the packaging,
//! the Windows file metadata and DeckCraft's merges keep).

/// The app's name.
pub const NAME: &str = "DeckTeX";

/// DeckTeX's version: its releases are numbered on their own.
pub const VERSION: &str = "0.3.1";

/// "0.1.0 (based on DeckCraft 0.21.0)": DeckTeX's version and the DeckCraft version `deckcraft`
/// it is built on.
pub fn version_with_base(deckcraft: &str) -> String {
    format!("{VERSION} (based on DeckCraft {deckcraft})")
}
