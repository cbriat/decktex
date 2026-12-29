DeckTeX 0.4.0 plays your talks in any browser, adds detail slides for the questions you expect,
and lets a figure come up full screen with one click.

## What's new

- **Export to reveal.js.** File ▸ Export ▸ reveal.js presentation (.html) writes one file that plays
  offline in any browser, on Linux, Windows, macOS or a borrowed computer. The slides look exactly as
  in DeckTeX (equations, LaTeX boxes and fonts included), clicks reveal what the show reveals, videos
  play, links work, hidden slides stay hidden, and your notes are in reveal.js's speaker view (press S).
- **Detail slides.** Make a slide a detail of the slide above it: right-click it and choose Make
  Detail Slide, or use Slide Show ▸ Detail Slide. In the show, → passes the details by to the next
  main slide and ← goes back to it, while ↓, Space, clicks and clickers go through every slide. Keep
  derivations, proofs and backup slides in the talk and show them only when a question calls for
  them. The slide list marks them, PowerPoint files keep them, and a reveal.js export stacks them
  vertically under their main slide.
- **Enlarge in Show.** Select a figure and choose Picture Format ▸ Enlarge in Show. In the show a
  click on it brings it up full screen, sharp; the next click or Esc goes back. In a reveal.js export
  it opens in reveal.js's viewer.
- **Fixed:** exporting to LaTeX from the app wrote the pictures under wrong names (`talk1.tex`,
  `talk2.tex`…); they are now written beside the `.tex` under the names it uses.

Everything else is as in [DeckTeX 0.3.1](https://github.com/cbriat/decktex/releases/tag/decktex-v0.3.1).

## Downloads

| System | File |
|---|---|
| macOS (Apple silicon) | `decktex-0.4.0-macos-aarch64.dmg`, and the command-line tool `decktex-cli-0.4.0-macos-aarch64.zip` |
| Linux (x86_64) | `decktex-0.4.0-linux-x86_64.AppImage` (any distribution), or `decktex-0.4.0-linux-x86_64.tar.gz` |
| Windows (x64) | `decktex-0.4.0-windows-x64-portable.zip`: unzip and run `decktex.exe` (needs the Visual C++ redistributable, which most PCs have) |

`SHA256SUMS.txt` lists a checksum for every file.

**These builds are not signed.** The first time:

- **macOS**: open the DMG and drag DeckTeX to Applications. On first launch macOS says it cannot
  check the app: open System Settings ▸ Privacy & Security and choose **Open Anyway** (or run
  `xattr -dr com.apple.quarantine /Applications/DeckTeX.app` once).
- **Windows**: SmartScreen may warn about an unknown publisher: choose **More info ▸ Run anyway**.
- **Linux**: make the AppImage executable (`chmod +x decktex-0.4.0-linux-x86_64.AppImage`) and run it.

## Good to know

- Inside, DeckTeX keeps DeckCraft's names: the programs are `deckcraft` and `deckcraft-cli`, and
  presentations save as `.deckcraft` (or `.pptx`). If you also use DeckCraft, both share the same
  settings folder.
- Equation typesetting and the LaTeX export's PDF use the built-in TeX engine; the `.tex` export
  also typesets with your own TeX installation (LuaLaTeX or XeLaTeX for the deck's own fonts).
- Keynote decks open once saved from Keynote as PowerPoint (`.pptx`), or as PDF (then as pictures);
  `.key` files are not read directly. Google Slides decks open once downloaded as PowerPoint or PDF.
- PDFs open as slides in the desktop app, not in the web version.
- A reveal.js export keeps everything in one file, videos included, so it can be large. Its text is
  part of the slide pictures: it looks exactly as in DeckTeX but cannot be selected or searched.
- Online videos need `yt-dlp` (and `ffmpeg` to re-encode), installed separately.

DeckTeX is open source under MIT OR Apache-2.0. It includes DeckCraft by the ArtCraft team and is not
made, sponsored or endorsed by them.
