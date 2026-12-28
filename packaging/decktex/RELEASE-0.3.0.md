DeckTeX 0.3.0 opens any PDF as slides, puts TikZ and pgfplots figures on the slides with no setup,
and makes the slides and the LaTeX export agree even more closely.

## What's new

- **Any PDF as slides.** File ▸ Open a PDF from any tool (a beamer talk, a deck exported from Keynote,
  Google Slides or anything else): a slide per page, each shown from the PDF itself, sharp at any
  zoom, and the deck stays the size of the PDF. The pages are pictures, so their text cannot be
  edited. The LaTeX export includes each page from the PDF, and a PowerPoint copy gets each page as
  a picture.
- **TikZ, pgfplots and more in LaTeX boxes, with no setup.** A box that draws with TikZ or plots with
  pgfplots loads them itself, and a `\usepackage` line written in a box (for `tikz-cd`, say) goes where
  LaTeX needs it. Block diagrams, plots and commutative diagrams come out as they would in LaTeX.
- **The slides and the LaTeX export agree.** LaTeX boxes are set with the same preamble, mathematics
  and fonts on the slides as in the export, so their text and maths look the same in both. In the
  export, frames with diagrams or matrices that use `&` work, and boxes keep their font size.
- **Support DeckTeX on Ko-fi**, from Help ▸ Support DeckTeX on Ko-fi, the About window or File ▸ Info.
  A link only, with no reminders.
- **DeckTeX in its own words.** The About window and the version now name DeckTeX alone; the credits
  to DeckCraft stay in the About window, the README and the NOTICE file.

Everything else is as in [DeckTeX 0.2.0](https://github.com/cbriat/decktex/releases/tag/decktex-v0.2.0).

## Downloads

| System | File |
|---|---|
| macOS (Apple silicon) | `decktex-0.3.0-macos-aarch64.dmg`, and the command-line tool `decktex-cli-0.3.0-macos-aarch64.zip` |
| Linux (x86_64) | `decktex-0.3.0-linux-x86_64.AppImage` (any distribution), or `decktex-0.3.0-linux-x86_64.tar.gz` |
| Windows (x64) | `decktex-0.3.0-windows-x64-portable.zip`: unzip and run `decktex.exe` (needs the Visual C++ redistributable, which most PCs have) |

`SHA256SUMS.txt` lists a checksum for every file.

**These builds are not signed.** The first time:

- **macOS**: open the DMG and drag DeckTeX to Applications. On first launch macOS says it cannot
  check the app: open System Settings ▸ Privacy & Security and choose **Open Anyway** (or run
  `xattr -dr com.apple.quarantine /Applications/DeckTeX.app` once).
- **Windows**: SmartScreen may warn about an unknown publisher: choose **More info ▸ Run anyway**.
- **Linux**: make the AppImage executable (`chmod +x decktex-0.3.0-linux-x86_64.AppImage`) and run it.

## Good to know

- Inside, DeckTeX keeps DeckCraft's names: the programs are `deckcraft` and `deckcraft-cli`, and
  presentations save as `.deckcraft` (or `.pptx`). If you also use DeckCraft, both share the same
  settings folder.
- Equation typesetting and the LaTeX export's PDF use the built-in TeX engine; the `.tex` export
  also typesets with your own TeX installation (LuaLaTeX or XeLaTeX for the deck's own fonts).
- Keynote decks open once saved from Keynote as PowerPoint (`.pptx`), or as PDF (then as pictures);
  `.key` files are not read directly. Google Slides decks open once downloaded as PowerPoint or PDF.
- PDFs open as slides in the desktop app, not in the web version.
- Online videos need `yt-dlp` (and `ffmpeg` to re-encode), installed separately.

DeckTeX is open source under MIT OR Apache-2.0. It includes DeckCraft by the ArtCraft team and is not
made, sponsored or endorsed by them.
