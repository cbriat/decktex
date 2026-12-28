use std::collections::HashMap;

use deckcraft_model::text::RunKind;
use deckcraft_model::{PhType, ShapeKind};

/// A one-pixel PNG.
fn png() -> Vec<u8> {
    deckcraft_render::Image { width: 2, height: 1, pixels: vec![255, 0, 0, 255, 0, 0, 255, 255] }.to_png()
}

const TALK: &str = r#"\documentclass[11pt,aspectratio=169]{beamer}
\usepackage{amsmath}
\newcommand{\warn}[1]{\textcolor{red}{#1}}
\def\E{\mathbb{E}}
\title{A talk\\ in two lines}
\author{Speaker \\ Institution}
\date{Today}
\begin{document}
\frame{\maketitle}
\section{Setting}
\frame{\frametitle{Contents}\tableofcontents[currentsection]}
\frame{\frametitle{Text}
\begin{itemize}
  \item First, with $\E[X]$ and \warn{care}\footnote{A note.}
  \item<2-> Second \cite{Key:20}
\end{itemize}
\pause
A closing line.
}
\begin{frame}{Mixed}
\begin{columns}
\begin{column}{0.5\textwidth}
\begin{block}{Claim}
It holds.
\end{block}
\end{column}
\begin{column}{0.4\textwidth}
\includegraphics[width=\textwidth]{figs/plot}
\end{column}
\end{columns}
\begin{tabular}{cc} a & b \end{tabular}
\includegraphics{missing}
\end{frame}
\frame{\frametitle{Alternatives}
\only<1>{\includegraphics[width=0.5\textwidth]{figs/plot}}
\only<2>{\includegraphics[width=0.5\textwidth]{figs/plot.png}}
}
\end{document}
"#;

#[test]
fn a_beamer_talk_becomes_slides_with_its_sections_overlays_macros_blocks_and_pictures() {
    let files: HashMap<&str, Vec<u8>> = [("figs/plot.png", png())].into_iter().collect();
    let read = |rel: &str| files.get(rel).map(|b| (format!("/talk/{rel}"), b.clone()));
    let (doc, notes) = super::import(TALK, &read).unwrap();
    assert_eq!(doc.slides.len(), 5, "title, outline, text, mixed, alternatives");
    assert!(doc.slide_size.width > doc.slide_size.height * 1.7, "16:9 as the class says");
    // Sections: the title slide before the first one, as no beamer section.
    let names: Vec<&str> = doc.sections.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Default Section", "Setting"]);
    assert_eq!(crate::cmd::outline::kind_of(&doc.slides[1]), Some(Some(0)), "an outline that opens its section");
    // The title page: the title on its slide, the author's lines under it.
    let texts = |i: usize| -> Vec<String> { doc.slides[i].shapes.iter().filter_map(|s| s.text.as_ref()).map(|t| t.text()).collect() };
    assert!(texts(0).iter().any(|t| t.contains("A talk")) && texts(0).iter().any(|t| t.contains("Institution")), "{:?}", texts(0));

    // A frame of text fills the content placeholder: items, overlays, mathematics, colour, notes.
    let body = doc.slides[2].shapes.iter().find(|s| matches!(s.ph_type(), Some(PhType::Obj | PhType::Body))).and_then(|s| s.text.as_ref()).unwrap();
    let paras = &body.paragraphs;
    assert!(paras.iter().any(|p| p.overlay.as_ref().is_some_and(|o| o.spec == "2-")), "the second item shows from step 2");
    assert!(paras.iter().any(|p| p.overlay.as_ref().is_some_and(|o| o.pause)), "the pause before the closing line");
    let runs: Vec<_> = paras.iter().flat_map(|p| p.runs.iter()).collect();
    assert!(
        runs.iter().any(|r| matches!(&r.kind, RunKind::Equation { latex, display: false, .. } if latex.contains("\\E"))),
        "mathematics left to TeX"
    );
    assert!(doc.latex.as_ref().is_some_and(|l| l.preamble.contains("\\def\\E")), "with the talk's macros in the deck's preamble");
    assert!(runs.iter().any(|r| r.text == "care" && r.props.fill.is_some()), "a text macro expanded: coloured");
    assert!(runs.iter().any(|r| matches!(&r.kind, RunKind::Cite { keys, .. } if keys == &["Key:20"])));
    assert!(runs.iter().any(|r| matches!(&r.kind, RunKind::Footnote { text } if text == "A note.")));

    // Mixed content: a block and a picture side by side, LaTeX kept as a LaTeX box under them.
    let mixed = &doc.slides[3];
    let block = mixed.shapes.iter().find(|s| crate::cmd::block::kind_of(s).is_some()).and_then(|s| s.xfrm).unwrap();
    let picture = mixed.shapes.iter().find(|s| matches!(s.kind, ShapeKind::Picture { .. })).and_then(|s| s.xfrm).unwrap();
    assert!(picture.x >= block.x + block.w, "columns side by side");
    let latex = mixed.shapes.iter().find(|s| s.text.as_ref().is_some_and(|t| t.latex.is_some())).unwrap();
    let lx = latex.xfrm.unwrap();
    assert!(lx.y >= block.y + block.h && lx.y >= picture.y + picture.h, "under the columns");
    assert!(latex.text.as_ref().and_then(|t| t.latex.as_ref()).is_some_and(|l| l.source.contains("\\begin{tabular}")));
    assert!(notes.iter().any(|n| n.contains("missing")), "the missing picture reported: {notes:?}");

    // `\only` alternatives take the same place, each on its step; the file is stored once.
    let alts: Vec<_> = doc.slides[4].shapes.iter().filter(|s| matches!(s.kind, ShapeKind::Picture { .. })).collect();
    assert_eq!(alts.len(), 2);
    let (a, b) = (alts[0].xfrm.unwrap(), alts[1].xfrm.unwrap());
    assert!((a.y - b.y).abs() < 0.5, "one over the other");
    let specs: Vec<&str> = alts.iter().filter_map(|s| s.overlay.as_ref()).map(|o| o.spec.as_str()).collect();
    assert_eq!(specs, ["1", "2"]);
    assert_eq!(doc.media.len(), 1);
}

#[test]
fn hostile_latex_imports_without_panicking() {
    for src in [
        "",
        "\\begin{document}",
        "\\begin{document}\\frame{",
        "\\begin{document}\\begin{frame}\\begin{itemize}\\item<",
        "\\newcommand{\\a}{\\a}\\begin{document}\\frame{\\a}\\end{document}",
        "\\def\\b#1{\\b{#1#1}}\\begin{document}\\frame{\\b{x}}\\end{document}",
        "\\begin{document}\\frame{$$ \\[ \\only<1{x} \\textcolor{}{}}\\end{document}",
        "\\begin{document}\\section{\\frame{}}\\begin{frame}{\\end{frame}",
    ] {
        let _ = super::import(src, &|_| None);
    }
}

#[test]
fn user_environments_expand_and_textpos_places_its_blocks_on_the_page() {
    let src = r#"\documentclass{beamer}
\usepackage[absolute,overlay]{textpos}
\newenvironment{iblock}[1]{\begin{block}{#1}\begin{itemize}}{\end{itemize}\end{block}}
\begin{document}
\begin{frame}
\frametitle{\begin{flushright}Right title\end{flushright}}
\begin{iblock}{Points}
\item One
\item Two
\end{iblock}
\begin{textblock}{4}(12,8)
\includegraphics[width=\linewidth]{pic}
\end{textblock}
\end{frame}
\end{document}
"#;
    let pic = png();
    let read = |rel: &str| (rel == "pic.png").then(|| ("/t/pic.png".to_owned(), pic.clone()));
    let (doc, _) = super::import(src, &read).unwrap();
    let slide = &doc.slides[0];
    // The environment is a block holding the list.
    let block = slide.shapes.iter().find(|s| crate::cmd::block::kind_of(s).is_some()).unwrap();
    let ShapeKind::Table(t) = &block.kind else { panic!("a block") };
    assert_eq!(t.rows[0].cells[0].text.text(), "Points");
    assert!(t.rows[1].cells[0].text.paragraphs.len() == 2, "its two items");
    // textpos: 12 and 8 sixteenths of the page from its top left.
    let x = slide.shapes.iter().find(|s| matches!(s.kind, ShapeKind::Picture { .. })).and_then(|s| s.xfrm).unwrap();
    let (w, h) = (doc.slide_size.width, doc.slide_size.height);
    assert!((x.x - w * 12.0 / 16.0).abs() < 1.0 && (x.y - h * 8.0 / 16.0).abs() < 1.0, "{x:?}");
    // The title, set right, without the environment's name.
    let title = slide.shapes.iter().find(|s| s.ph_type().is_some_and(PhType::is_title)).and_then(|s| s.text.as_ref()).unwrap();
    assert_eq!(title.text(), "Right title");
    assert_eq!(title.paragraphs[0].props.align, Some(deckcraft_model::text::Align::Right));
}
