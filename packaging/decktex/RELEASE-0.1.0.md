DeckTeX 0.1.0 is the first release: a WYSIWYG slide editor for people who write beamer, with
TeX-typeset equations in the text, beamer's overlays and an export to beamer. It is built on
DeckCraft 0.21.0 by the ArtCraft team, and keeps everything DeckCraft does (PowerPoint files in and
out, themes, shapes, tables, charts, animations, the slide show, PDF export).

## What's in it

- **Equations in the text.** Type `$…$` (inline) or `$$…$$` (displayed) in any text box; TeX sets
  them on the line's baseline, in the text's size, in Latin Modern (sans-serif mathematics in
  sans-serif text). Double-click to edit, Cmd+Enter to finish. `\label`, `\ref` and `\eqref` number
  and cite them. An Equation tab gathers structures and symbols; PowerPoint's equations are read and
  can be converted to LaTeX.
- **Beamer overlays.** `\pause`, steps (`<2->`, `<1,3>`), one item at a step, `\alert<n>`, `\only`,
  typed in the text or set from Slide Show ▸ Overlays; the show plays them, and the PDF export can
  give a page per step.
- **Export to beamer** (File ▸ Export ▸ LaTeX): a `.tex` and its pictures, each shape at its place,
  shapes as TikZ, charts as pgfplots, tables with their fills, SVG pictures as vector PDF, the
  backgrounds and master graphics as one macro a layout, the deck's typefaces with fontspec, and
  overlays and animations as beamer steps. It can also be typeset straight to PDF by the built-in
  TeX engine.
- **Online videos** from a link, through your installed `yt-dlp` (resolution, excerpt, re-encoding
  smaller with `ffmpeg`).
- **SVG pictures**, sharp at any zoom; **Presenter View on two displays** with a swap button;
  **font weights** as PowerPoint names them ("Helvetica Neue Light"); a **native macOS menu bar**.

## Downloads

| System | File |
|---|---|
| macOS (Apple silicon) | `decktex-0.1.0-macos-aarch64.dmg`, and the command-line tool `decktex-cli-0.1.0-macos-aarch64.zip` |
| Linux (x86_64) | `decktex-0.1.0-linux-x86_64.AppImage` (any distribution), or `decktex-0.1.0-linux-x86_64.tar.gz` |
| Windows (x64) | `decktex-0.1.0-windows-x64-portable.zip`: unzip and run `decktex.exe` (needs the Visual C++ redistributable, which most PCs have) |

`SHA256SUMS.txt` lists a checksum for every file.

**These builds are not signed.** The first time:

- **macOS**: open the DMG and drag DeckTeX to Applications. On first launch macOS says it cannot
  check the app: open System Settings ▸ Privacy & Security and choose **Open Anyway** (or run
  `xattr -dr com.apple.quarantine /Applications/DeckCraft.app` once).
- **Windows**: SmartScreen may warn about an unknown publisher: choose **More info ▸ Run anyway**.
- **Linux**: make the AppImage executable (`chmod +x decktex-0.1.0-linux-x86_64.AppImage`) and run it.

## Good to know

- The app shows the name DeckTeX; inside, it keeps DeckCraft's names: the app bundle is
  `DeckCraft.app`, the programs are `deckcraft` and `deckcraft-cli`, and presentations save as
  `.deckcraft` (or `.pptx`). If you also use DeckCraft, both share the same settings folder.
- Equation typesetting and the LaTeX export's PDF use the built-in TeX engine; the `.tex` export
  also typesets with your own TeX installation (LuaLaTeX or XeLaTeX for the deck's own fonts).
- Online videos need `yt-dlp` (and `ffmpeg` to re-encode), installed separately.

DeckTeX is open source under MIT OR Apache-2.0. Based on DeckCraft by the ArtCraft team; not made,
sponsored or endorsed by them.
