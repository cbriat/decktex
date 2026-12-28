//! The font folders of a TeX installation, so that decks set in TeX's typefaces (CMU Serif,
//! TeX Gyre, Libertinus, STIX Two…) draw as themselves, as the exported LaTeX sets them.

use std::path::{Path, PathBuf};

/// The OpenType and TrueType folders of the TeX installations found under `root` (`/` on a
/// running system): MacTeX's current one, the newest TeX Live year, a distribution's packaged
/// TeX Live, and MiKTeX on Windows (`local_app_data` and `program_files` name its folders).
/// Each folder once, those that exist only.
pub fn tex_font_dirs_under(root: &Path, local_app_data: Option<&Path>, program_files: Option<&Path>) -> Vec<PathBuf> {
    let mut trees: Vec<PathBuf> = vec![root.join("Library/TeX/Root/texmf-dist")];
    for years in [root.join("usr/local/texlive"), root.join("texlive")] {
        if let Some(newest) = newest_year(&years) {
            trees.push(newest.join("texmf-dist"));
        }
    }
    trees.extend(["usr/share/texlive/texmf-dist", "usr/share/texmf-dist", "usr/share/texmf"].map(|t| root.join(t)));
    trees.extend(local_app_data.map(|d| d.join("Programs/MiKTeX")));
    trees.extend(program_files.map(|d| d.join("MiKTeX")));
    let mut out: Vec<PathBuf> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();
    for tree in trees {
        for kind in ["opentype", "truetype"] {
            let dir = tree.join("fonts").join(kind);
            // (MacTeX's `Root` is a link to the year's tree: the same folder twice.)
            let Ok(real) = dir.canonicalize() else { continue };
            if real.is_dir() && !seen.contains(&real) {
                seen.push(real);
                out.push(dir);
            }
        }
    }
    out
}

/// The TeX installation's font folders on this machine ([`tex_font_dirs_under`] from `/`, or
/// the system drive on Windows).
pub fn tex_font_dirs() -> Vec<PathBuf> {
    let root = if cfg!(windows) {
        // ("C:" names the drive's current folder; "C:\\" its root.)
        std::env::var_os("SystemDrive").map_or_else(
            || PathBuf::from("C:\\"),
            |mut drive| {
                drive.push("\\");
                PathBuf::from(drive)
            },
        )
    } else {
        PathBuf::from("/")
    };
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let programs = std::env::var_os("ProgramFiles").map(PathBuf::from);
    tex_font_dirs_under(&root, local.as_deref(), programs.as_deref())
}

/// The newest year folder (`2025`) in a TeX Live parent folder.
fn newest_year(parent: &Path) -> Option<PathBuf> {
    std::fs::read_dir(parent)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()).map(|y| (y, e.path())))
        .filter(|(y, p)| (1990..3000).contains(y) && p.is_dir())
        .max_by_key(|(y, _)| *y)
        .map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_tex_live_year_gives_its_font_folders_once() {
        let root = std::env::temp_dir().join(format!("deckcraft-tex-fonts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for year in ["2023", "2025"] {
            std::fs::create_dir_all(root.join(format!("usr/local/texlive/{year}/texmf-dist/fonts/opentype/public/cm-unicode"))).unwrap();
        }
        std::fs::create_dir_all(root.join("usr/local/texlive/2025/texmf-dist/fonts/truetype")).unwrap();
        let dirs = tex_font_dirs_under(&root, None, None);
        let newest = root.join("usr/local/texlive/2025/texmf-dist/fonts");
        assert_eq!(dirs, vec![newest.join("opentype"), newest.join("truetype")]);
        assert!(tex_font_dirs_under(&root.join("nowhere"), None, None).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
