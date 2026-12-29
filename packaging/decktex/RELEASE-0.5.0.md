DeckTeX 0.5.0 adds code boxes that reveal your code line by line, lets earlier points fade as the
next one comes, and lists the slide show's keys on `?`.

## What's new

- **Code boxes.** Insert ▸ Text ▸ Code: type or paste code and choose its language (Python, MATLAB /
  Octave, Julia, R, C / C++, Rust, JavaScript / TypeScript, shell, LaTeX). Keywords, strings,
  comments and numbers are coloured, again after every edit; lines can be numbered. Highlight lines
  step by step as reveal.js does: `1|3-5|8` shows line 1 when the slide appears, lines 3 to 5 at the
  next click and line 8 at the one after, the other lines dimmed. The PDF with a page per step, the
  reveal.js export and the LaTeX export (`\uncover` with transparent covering) do the same.
- **Earlier points fade as the next one comes.** Animations ▸ Effect Options ▸ After Animation ▸ Dim
  to Grey (or Hide After Animation, Hide on Next Click). Dimming also works on text built paragraph by
  paragraph now, and starts when the next point comes, not as soon as a point appears.
- **`?` in the slide show** lists its keys (F1 too); the next key or click closes the list.
- **The slide show's grid of all slides** says which main slide a detail slide belongs to.
- **Fixed:** equations in decks saved from Keynote lost the spaces between their words ("with y*
  independent of d" ran together); they keep them now.
- **Changed:** the reveal.js export leaves hidden slides out of the file, as the PDF export does;
  tick Include hidden slides to keep them (reveal.js then hides them while the talk plays).

Everything else is as in [DeckTeX 0.4.0](https://github.com/cbriat/decktex/releases/tag/decktex-v0.4.0).

## Downloads

| System | File |
|---|---|
| macOS (Apple silicon) | `decktex-0.5.0-macos-aarch64.dmg`, and the command-line tool `decktex-cli-0.5.0-macos-aarch64.zip` |
| Linux (x86_64) | `decktex-0.5.0-linux-x86_64.AppImage` (any distribution), or `decktex-0.5.0-linux-x86_64.tar.gz` |
| Windows (x64) | `decktex-0.5.0-windows-x64-portable.zip`: unzip and run `decktex.exe` (needs the Visual C++ redistributable, which most PCs have) |

`SHA256SUMS.txt` lists a checksum for every file.

**These builds are not signed.** The first time:

- **macOS**: open the DMG and drag DeckTeX to Applications. On first launch macOS says it cannot
  check the app: open System Settings ▸ Privacy & Security and choose **Open Anyway** (or run
  `xattr -dr com.apple.quarantine /Applications/DeckTeX.app` once).
- **Windows**: SmartScreen may warn about an unknown publisher: choose **More info ▸ Run anyway**.
- **Linux**: make the AppImage executable (`chmod +x decktex-0.5.0-linux-x86_64.AppImage`) and run it.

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
