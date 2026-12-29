<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/ai.storyteller.deckcraft.png" width="128" height="128" alt="DeckTeX icon: a deck of slides, the front one showing the LaTeX logo">
</p>

<h1 align="center">DeckTeX</h1>

<p align="center">
  <b>Slides with LaTeX inside: a WYSIWYG presentation editor for people who write beamer, in pure Rust.</b>
</p>

<p align="center">
  An open-source presentation editor with TeX at its heart: equations and TikZ figures typeset on the
  slides, beamer's overlays, citations, blocks and section navigation, and an export to a beamer
  <code>.tex</code> that typesets as the slides look. It opens and saves PowerPoint files, and opens
  beamer talks and PDFs.
</p>

<p align="center">
  <img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat-square">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-b7410e?style=flat-square">
  <img alt="Status: early development" src="https://img.shields.io/badge/status-early%20development-f26b1d?style=flat-square">
</p>

## Download

[DeckTeX releases](https://github.com/cbriat/decktex/releases): macOS (Apple silicon), Linux and
Windows. The builds are not signed yet; each release says how to open them the first time.

## What DeckTeX does

- **Equations in the text, typeset by TeX.** Type `$…$` in any text box and it becomes an equation
  that sits on the line's baseline, in the text's size; `$$…$$` on its own line is a displayed one.
  Double-click to edit; Cmd+Enter finishes. Equations are set by [retex](https://crates.io/crates/retex),
  a TeX engine built in, in sans-serif mathematics when the text is sans-serif, as beamer does.
  Numbered equations take `\label`, and `\ref` and `\eqref` follow them. An Equation tab offers
  structures and symbols, and PowerPoint's own equations are read and converted to LaTeX.
- **LaTeX boxes** for anything LaTeX can set: TikZ and pgfplots figures, commutative diagrams,
  `\usepackage` included. They look the same on the slides and in the export.
- **Beamer's tools.**
  - Overlays: `\pause`, `\only`, `\visible`, `\uncover`, `\onslide`, `\alert` and steps such as
    `<2->`, typed in the text or set from Slide Show ▸ Overlays; the show plays them step by step.
  - Citations from your BibTeX files (`\cite`, `\citep`, `\citet`, Insert ▸ Citation) and a
    reference list slide.
  - Blocks (block, alert, example, theorem, lemma, definition, proof…), footnotes, and outline
    slides from the deck's sections.
  - Section navigation: a section bar, a section list or a progress line on the slide master
    (Design ▸ Navigation), and the slide count, talk title, speaker or section in footers
    (Insert ▸ Deck Field).
- **Starters and themes for talks**: Section Bar, Serif Seminar, Zurich, EECI, Sidebar, Info Footer,
  Progress Line, Chalkboard.
- **Opening talks from elsewhere.** A beamer `.tex` talk opens as editable slides. Any PDF (a beamer
  talk, a deck exported from Keynote, Google Slides or anything else) opens as a slide per page, each
  shown from the PDF itself, sharp at any zoom; the pages are pictures, so their text cannot be edited.
  The fonts of your TeX installation (CMU Serif, TeX Gyre, Libertinus…) show on the slides.
- **Export to beamer.** File ▸ Export ▸ LaTeX writes a `.tex` document and its pictures:
  - one frame a slide, each shape at its place (`textpos`), text with its fonts, sizes, colours,
    lists and equations, placed as the slide shows it;
  - shapes and connectors as TikZ, charts as pgfplots, tables with their fills and borders, SVG,
    EMF and WMF pictures as vector PDF;
  - the backgrounds and master graphics as one macro a layout, the deck's typefaces with fontspec;
  - overlays and animations (on click, with or after the previous one, paragraph by paragraph,
    exits) as the steps the show plays.

  It can also be typeset straight to PDF by the built-in TeX engine.
- **Export to reveal.js.** File ▸ Export ▸ reveal.js presentation writes one `.html` file that plays
  offline in any browser, on any system: the slides look as in DeckTeX, clicks reveal what the show
  reveals, videos play, links work, and your notes are in reveal.js's speaker view.
- **Detail slides.** Make a slide a detail of the slide above it (its menu, or Slide Show ▸ Detail
  Slide): in the show → passes the details by and ↓ goes into them, so derivations and backup slides
  wait in the talk until a question calls for them. A reveal.js export stacks them vertically.
- **Enlarge in Show.** Mark a figure with Picture Format ▸ Enlarge in Show and a click on it in the
  show brings it up full screen; the next click goes back.
- **Code boxes.** Insert ▸ Code: code coloured for its language (Python, MATLAB/Octave, Julia, R,
  C/C++, Rust, JavaScript, shell, LaTeX), with line numbers if you like, and lines highlighted step by
  step as reveal.js does (`1|3-5|8`), in the show and in every export.
- **Earlier points fade** as the next one comes (Effect Options ▸ After Animation ▸ Dim to Grey), and
  `?` in the show lists its keys.
- **Online videos.** Insert a video from a link through your own installed `yt-dlp`: choose the
  resolution, take an excerpt, and have `ffmpeg` re-encode it smaller, with progress and cancel.
- **Presenter view on two displays**: the show on the projector, the presenter view on your screen,
  and a button to swap them.

DeckTeX also does everything a presentation editor does: themes and layouts, 150+ shapes, tables,
charts, diagrams, pictures (SVG included), video and audio, transitions and animations, the slide
show, PowerPoint files in and out, PDF export, and a command for every action that the CLI and AI
agents (MCP) can drive. These come from [DeckCraft](https://github.com/storytold/deckcraft), whose
README describes them in detail.

## Building from source

DeckTeX builds as DeckCraft does: the crates, commands and file format keep DeckCraft's names
(`deckcraft-*`, `.deckcraft`), so DeckCraft's changes can still be merged in.

```sh
git clone -b latex https://github.com/cbriat/decktex
cd decktex
cargo run --release -p deckcraft            # the app
cargo run --release -p deckcraft-cli -- render --sample --all --scale 1 out/
```

On Linux the build also needs the ALSA headers (`alsa-lib-devel`, `libasound2-dev` or `alsa-lib`).
Fonts come from [craft-fonts](https://github.com/storytold/craft-fonts): clone it next to this
repository (`../craft-fonts`) and builds embed it; without it the app uses your system fonts.
Online video import needs `yt-dlp` and, to re-encode, `ffmpeg` (for example from Homebrew).
LaTeX export typesets with any TeX installation (LuaLaTeX or XeLaTeX for the deck's own fonts),
or with the built-in engine.

Every action is a command, for scripts and agents as for the buttons:

```sh
deckcraft-cli commands overlay.         # list commands
deckcraft-cli run --in talk.pptx --export talk.tex      # a beamer document and its pictures
deckcraft-cli mcp --automation-read-root DIR --automation-write-root DIR
```

## Following DeckCraft

DeckTeX lives on the `latex` branch of a fork of DeckCraft and keeps DeckCraft's code layout, so
DeckCraft's improvements can be merged as they come:

```sh
git remote add upstream https://github.com/storytold/deckcraft   # once
git fetch upstream --tags
git merge v0.22.0                                                # a DeckCraft release
```

## Support

DeckTeX is free and open source. If it is useful to you, you can support its development on
[Ko-fi](https://ko-fi.com/cbriat), also from **Help ▸ Support DeckTeX on Ko-fi** or the About window.

## License and credits

<a href="https://github.com/cbriat"><img src="https://raw.githubusercontent.com/cbriat/cbriat/HEAD/logos/svg/t1e-seal-indigo.svg" width="64" height="64" align="right" alt="CB seal"></a>

DeckTeX is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option,
like DeckCraft. Copyright (c) 2026 Corentin Briat for DeckTeX's changes; copyright (c) 2026
ArtCraft Team and the DeckCraft contributors for DeckCraft. The files DeckTeX changes are those its
git history shows changed since DeckCraft v0.21.0. Required notices are in [NOTICE](NOTICE).

Bundled fonts, icons, images and other assets keep their own open licenses; each one is listed
with its author, source and license in [ATTRIBUTION.md](ATTRIBUTION.md).

The ArtCraft name, wordmark and logos are trademarks of the ArtCraft Team
([terms](docs/brand/LICENSE-brand.txt)); DeckTeX does not use them. DeckTeX is based on DeckCraft
by the ArtCraft team.
