//! Opening a beamer talk (`.tex`): its frames become slides, on the Zurich design when the talk
//! uses the Swiss university class it is made after, else on the default design in Latin Modern.
//! Sections, the title page, outlines (`\tableofcontents`), lists, equations (with the talk's own
//! macros, which the deck's preamble keeps), blocks and theorems, columns, pictures (PDF figures
//! included), citations, footnotes, notes and overlays (`\pause`, `<2->`, `\only`) come across;
//! anything else stays LaTeX in a LaTeX box. What could not be carried over is reported.

mod build;
mod parse;
mod scan;

use std::collections::HashMap;

use deckcraft_model::Presentation;

use crate::Result;

/// Reads the beamer document `src`; `read` gets a file it names (a path relative to the
/// document) as its resolved path and bytes. The deck, and what to check in it.
pub fn import(src: &str, read: &dyn Fn(&str) -> Option<(String, Vec<u8>)>) -> Result<(Presentation, Vec<String>)> {
    // Windows line ends as TeX reads them: one line end, not two (a blank line would end a paragraph).
    let src = src.replace("\r\n", "\n").replace('\r', "\n");
    let (pre_src, body) = parse::split(&src);
    let pre = parse::preamble(&pre_src);
    if body.trim().is_empty() {
        return Err(crate::cmd::bad("file.open", "not a LaTeX document: no `\\begin{document}`"));
    }
    // The bibliography, for citations and the text of `\citeauthor`, `\citetitle`, `\citeyear`.
    let mut bib_files = Vec::new();
    let mut entries = Vec::new();
    for f in &pre.bib {
        let found = read(f).filter(|_| f.ends_with(".bib")).or_else(|| read(&format!("{f}.bib")));
        if let Some((path, bytes)) = found {
            entries.extend(deckcraft_model::bib::parse(&String::from_utf8_lossy(&bytes)));
            bib_files.push(path);
        }
    }
    let by_key: HashMap<String, deckcraft_model::bib::BibEntry> = entries.iter().map(|e| (e.key.clone(), e.clone())).collect();
    let mut parser = parse::Parser::new(&pre, &by_key);
    let parts = parser.body(&body);
    let mut warnings = std::mem::take(&mut parser.warnings);
    for f in &pre.bib {
        if !bib_files.iter().any(|p: &String| p.contains(f.trim_end_matches(".bib"))) {
            warnings.push(format!("bibliography `{f}` not found beside the document"));
        }
    }

    let (paper, size) = build::page(&pre.class_options);
    let doc = if pre.class.to_ascii_lowercase().contains("ethbeamer") {
        crate::templates::build("Zurich", size)?
    } else {
        let theme = deckcraft_model::theme::builtin_themes().into_iter().next().unwrap_or_default();
        deckcraft_model::defaults::blank_presentation(size, theme, false)
    };
    let mut b = build::Builder::new(doc, &pre, read, paper);
    b.parts(&parts)?;
    b.latex(bib_files, entries);
    b.stack();
    let (mut doc, mut more) = b.finish();
    if let Some(title) = Some(parse::Parser::new(&pre, &by_key).inline(&pre.title)).map(|t| build::plain_text(&t)).filter(|t| !t.is_empty()) {
        doc.props.title = title;
    }
    warnings.append(&mut more);
    Ok((doc, warnings))
}

#[cfg(test)]
mod tests;
