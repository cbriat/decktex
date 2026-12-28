DeckTeX 0.2.0 brings beamer's tools to the slides (overlays, citations, blocks, footnotes, outline
slides, section navigation), eight new starters and themes, opening beamer talks, and a LaTeX export
that typesets almost exactly as the slides look.

## What's new

### Beamer on the slides

- **Overlays as in beamer.** Type `\pause`, `\only<…>`, `\visible<…>`, `\uncover<…>`, `\onslide<…>` or
  `\alert<…>` in text, or set them from the Animations tab; the slide show steps through them and the
  `.tex` export writes them back.
- **Citations.** Attach your BibTeX files (Insert ▸ Bibliography…), cite with `\cite`, `\citep` or
  `\citet` or with Insert ▸ Citation, switch between author-year and numbered labels, and add a
  reference list slide (Insert ▸ References). The `.tex` export uses natbib and writes the cited
  entries as a `.bib` file.
- **Blocks.** Insert ▸ Block gives beamer's block, alert block, example block and theorem-like blocks
  (theorem, lemma, proposition, corollary, definition, remark, proof), exported as their environments.
- **Footnotes.** Type `\footnote{…}` or use Insert ▸ Footnote; the note shows at the slide's foot.
- **Outline slides.** Insert ▸ Outline builds a table of contents from the deck's sections,
  optionally repeated at each section with the current one highlighted; exported as
  `\tableofcontents`.
- **Section navigation.** Design ▸ Navigation puts a section bar, a section list or a progress line
  on the slide master; each slide shows its own section highlighted. Insert ▸ Deck Field adds the
  slide count, the talk title, the speaker (from File ▸ Properties) or the section name, for
  footers.

### Starters and themes

Eight new starters (File ▸ New), each with a matching theme: **Section Bar** and **Serif Seminar**,
after the author's own talks, **Zurich**, **EECI**, **Sidebar**, **Info Footer**, **Progress Line** and
**Chalkboard**.

### Opening and drawing decks

- **Beamer talks open as decks.** Open a beamer `.tex` file: frames become slides, with their titles,
  lists, blocks, equations, pictures (PDF included) and overlays.
- **Your TeX installation's fonts.** Fonts installed with TeX Live, MacTeX or MiKTeX (CMU Serif,
  TeX Gyre, Libertinus…) now show on the slides, so decks set in them look as they will in LaTeX.
- **Decks from Keynote and PowerPoint.** Fonts named the way Keynote writes them ("CMU Serif Roman")
  are found, bold and italic included. Displayed equations are centred as the file says and drawn at
  their own size, and aligned systems of equations stay left-aligned.

### The LaTeX export

The `.tex` export now matches the slides much more closely, measured against the slides on real
talks:

- Text lands where the slide shows it, whether set at the top, middle or bottom of its box, at the
  slide's line spacing, without hyphenation, and ragged right unless justified.
- Lists keep the slide's indents, spacing and markers.
- PowerPoint's own fonts (such as Franklin Gothic or Calibri from Office) are used when TeX cannot
  find them by name.
- Gradients keep all their colours and transparency, recoloured pictures keep their colours,
  rotated text boxes stay rotated, and hidden shapes stay out.
- EMF and WMF pictures go into the `.tex` as vector PDF.

Everything else is as in [DeckTeX 0.1.1](https://github.com/cbriat/decktex/releases/tag/decktex-v0.1.1).

## Downloads

| System | File |
|---|---|
| macOS (Apple silicon) | `decktex-0.2.0-macos-aarch64.dmg`, and the command-line tool `decktex-cli-0.2.0-macos-aarch64.zip` |
| Linux (x86_64) | `decktex-0.2.0-linux-x86_64.AppImage` (any distribution), or `decktex-0.2.0-linux-x86_64.tar.gz` |
| Windows (x64) | `decktex-0.2.0-windows-x64-portable.zip`: unzip and run `decktex.exe` (needs the Visual C++ redistributable, which most PCs have) |

`SHA256SUMS.txt` lists a checksum for every file.

**These builds are not signed.** The first time:

- **macOS**: open the DMG and drag DeckTeX to Applications. On first launch macOS says it cannot
  check the app: open System Settings ▸ Privacy & Security and choose **Open Anyway** (or run
  `xattr -dr com.apple.quarantine /Applications/DeckTeX.app` once).
- **Windows**: SmartScreen may warn about an unknown publisher: choose **More info ▸ Run anyway**.
- **Linux**: make the AppImage executable (`chmod +x decktex-0.2.0-linux-x86_64.AppImage`) and run it.

## Good to know

- Inside, DeckTeX keeps DeckCraft's names: the programs are `deckcraft` and `deckcraft-cli`, and
  presentations save as `.deckcraft` (or `.pptx`). If you also use DeckCraft, both share the same
  settings folder.
- Equation typesetting and the LaTeX export's PDF use the built-in TeX engine; the `.tex` export
  also typesets with your own TeX installation (LuaLaTeX or XeLaTeX for the deck's own fonts).
- Keynote decks open once saved from Keynote as PowerPoint (`.pptx`); `.key` files are not read
  directly. Google Slides decks open once downloaded as PowerPoint.
- Online videos need `yt-dlp` (and `ffmpeg` to re-encode), installed separately.

DeckTeX is open source under MIT OR Apache-2.0. Based on DeckCraft by the ArtCraft team; not made,
sponsored or endorsed by them.
