DeckTeX 0.5.1 makes Presenter View work with two or more screens, and shows equations in it.

## What's fixed

- **Presenter View on its own screen.** With a projector or a second monitor, the show goes to one
  screen and Presenter View fills the other. Before, DeckTeX did not see the other screens on macOS
  or Windows: Presenter View opened hidden behind the show.
- **A Presenter View laid out to use the screen:** the timer with Pause and Reset and the clock along
  the top; the current slide as large as possible, with the pen, laser pointer, All slides, Zoom,
  Black and White under it, and Previous / Slide n of m / Next below; the next slide and the notes on
  the right. The pen and the laser work from Presenter View and show on the audience's screen. The
  next slide is drawn sharper.
- **Equations in Presenter View and the show:** they showed as empty boxes when the pictures were
  drawn before typesetting had finished; they appear as soon as they are ready.

Everything else is as in [DeckTeX 0.5.0](https://github.com/cbriat/decktex/releases/tag/decktex-v0.5.0).

## Downloads

| System | File |
|---|---|
| macOS (Apple silicon) | `decktex-0.5.1-macos-aarch64.dmg`, and the command-line tool `decktex-cli-0.5.1-macos-aarch64.zip` |
| Linux (x86_64) | `decktex-0.5.1-linux-x86_64.AppImage` (any distribution), or `decktex-0.5.1-linux-x86_64.tar.gz` |
| Windows (x64) | `decktex-0.5.1-windows-x64-portable.zip`: unzip and run `decktex.exe` (needs the Visual C++ redistributable, which most PCs have) |

`SHA256SUMS.txt` lists a checksum for every file.

**These builds are not signed.** The first time:

- **macOS**: open the DMG and drag DeckTeX to Applications. On first launch macOS says it cannot
  check the app: open System Settings ▸ Privacy & Security and choose **Open Anyway** (or run
  `xattr -dr com.apple.quarantine /Applications/DeckTeX.app` once).
- **Windows**: SmartScreen may warn about an unknown publisher: choose **More info ▸ Run anyway**.
- **Linux**: make the AppImage executable (`chmod +x decktex-0.5.1-linux-x86_64.AppImage`) and run it.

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
