DeckTeX 0.1.1 brings picture crops to the export to beamer.

## What's new

- **Cropped pictures in the LaTeX export.** A picture cropped on the slide is cropped the same way in
  the `.tex`: the whole image file is kept and TikZ shows its kept part behind a clip, so the crop can
  be changed in the source (a comment gives it, e.g. `% cropped: left 25%, top 0%, …`). It works for
  PNG, JPEG, PDF and SVG pictures, and keeps vector pictures vector.
- **Rotated, flipped and see-through pictures** keep their rotation, flips and transparency in the
  `.tex` too.

Everything else is as in [DeckTeX 0.1.0](https://github.com/cbriat/decktex/releases/tag/decktex-v0.1.0).

## Downloads

| System | File |
|---|---|
| macOS (Apple silicon) | `decktex-0.1.1-macos-aarch64.dmg`, and the command-line tool `decktex-cli-0.1.1-macos-aarch64.zip` |
| Linux (x86_64) | `decktex-0.1.1-linux-x86_64.AppImage` (any distribution), or `decktex-0.1.1-linux-x86_64.tar.gz` |
| Windows (x64) | `decktex-0.1.1-windows-x64-portable.zip`: unzip and run `decktex.exe` (needs the Visual C++ redistributable, which most PCs have) |

`SHA256SUMS.txt` lists a checksum for every file.

**These builds are not signed.** The first time:

- **macOS**: open the DMG and drag DeckTeX to Applications. On first launch macOS says it cannot
  check the app: open System Settings ▸ Privacy & Security and choose **Open Anyway** (or run
  `xattr -dr com.apple.quarantine /Applications/DeckTeX.app` once).
- **Windows**: SmartScreen may warn about an unknown publisher: choose **More info ▸ Run anyway**.
- **Linux**: make the AppImage executable (`chmod +x decktex-0.1.1-linux-x86_64.AppImage`) and run it.

## Good to know

- Inside, DeckTeX keeps DeckCraft's names: the programs are `deckcraft` and `deckcraft-cli`, and
  presentations save as `.deckcraft` (or `.pptx`). If you also use DeckCraft, both share the same
  settings folder.
- Equation typesetting and the LaTeX export's PDF use the built-in TeX engine; the `.tex` export
  also typesets with your own TeX installation (LuaLaTeX or XeLaTeX for the deck's own fonts).
- Online videos need `yt-dlp` (and `ffmpeg` to re-encode), installed separately.

DeckTeX is open source under MIT OR Apache-2.0. Based on DeckCraft by the ArtCraft team; not made,
sponsored or endorsed by them.
