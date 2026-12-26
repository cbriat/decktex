//! The LaTeX document of a deck's boxes and the reading of its results.
//!
//! Every LaTeX box of the deck goes, in slide order, into one document after the deck's preamble,
//! so that counters (equation numbers), `\label`/`\ref` and citations run across the deck as they
//! would in a beamer file. Each box is a top-aligned `minipage` as wide as the box's text area,
//! so its baseline is the baseline of its first line, set in an `\hbox` whose height, depth and
//! width the document writes to the log, then put on a page of its own with the `preview`
//! package, the page exactly as large as the box.

/// TeX points (1/72.27 in) per PostScript point (1/72 in, DeckCraft's unit).
pub const TEX_PT_PER_BP: f64 = 72.27 / 72.0;

/// Scaled points per TeX point.
const SP_PER_PT: f64 = 65536.0;

/// The marker of the metrics lines in the log.
const METRICS: &str = "deckcraft-box:";

/// The preamble of a deck that has none of its own: beamer at 16:9 with Computer Modern (Latin
/// Modern) for text and mathematics, at any size.
pub const DEFAULT_PREAMBLE: &str = "\\documentclass[11pt,aspectratio=169]{beamer}\n\
\\usefonttheme{serif}\n\
\\usefonttheme{professionalfonts}\n\
\\usepackage{lmodern}\n\
\\usepackage{amsmath,amssymb}\n";

/// How a box's source is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BoxMode {
    /// Paragraphs in a top-aligned minipage as wide as the box.
    #[default]
    Text,
    /// An equation in the line: `$…$`.
    Inline,
    /// A displayed equation: `$\displaystyle …$`.
    Display,
}

/// The preamble of equations set in sans-serif text with no deck preamble: beamer's default font
/// theme, whose mathematics has sans-serif letters, with Latin Modern at any size.
pub const SANS_PREAMBLE: &str = "\\documentclass[11pt,aspectratio=169]{beamer}\n\
\\usepackage{lmodern}\n\
\\usepackage{amsmath,amssymb}\n";

/// One LaTeX box to typeset.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxSpec {
    /// How its source is set.
    pub mode: BoxMode,
    /// The shape's id.
    pub shape: u32,
    /// The LaTeX source of its text.
    pub source: String,
    /// The width of its text area, in PostScript points.
    pub width_bp: f64,
    /// Its type size, in TeX points.
    pub size_pt: f64,
}

/// The document of a deck and where each box's source sits in it.
#[derive(Clone, Debug)]
pub struct DeckDocument {
    pub text: String,
    /// Per box: the first and last line of its source in `text` (from 1), or `None` when the box
    /// was refused (see [`refusal`]) and left empty.
    pub lines: Vec<Option<(u32, u32)>>,
}

/// Why a box's source cannot go into the shared document without breaking the boxes after it.
pub fn refusal(source: &str) -> Option<&'static str> {
    let mut depth: i64 = 0;
    let mut escaped = false;
    let mut comment = false;
    for c in source.chars() {
        if comment {
            comment = c != '\n';
            continue;
        }
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '%' => comment = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth < 0 {
                    return Some("A closing brace has no opening brace: the box is not typeset.");
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Some("An opening brace is not closed: the box is not typeset.");
    }
    if source.contains("\\end{document}") || source.contains("\\begin{document}") {
        return Some("A box cannot begin or end the document: the box is not typeset.");
    }
    None
}

fn num(x: f64) -> String {
    let s = format!("{x:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" { "0".to_owned() } else { s.to_owned() }
}

/// The document of `boxes` after `preamble` (the deck's, or [`DEFAULT_PREAMBLE`] when blank).
pub fn deck_document(preamble: &str, boxes: &[BoxSpec]) -> DeckDocument {
    let preamble = if preamble.trim().is_empty() { DEFAULT_PREAMBLE } else { preamble };
    let mut text = String::new();
    if !preamble.contains("\\documentclass") {
        text.push_str("\\documentclass{article}\n");
    }
    text.push_str(preamble.trim_end());
    text.push_str("\n\\usepackage[active,tightpage]{preview}\n\\setlength\\PreviewBorder{0pt}\n\\begin{document}\n");
    let mut line = text.lines().count() as u32;
    let mut lines = Vec::with_capacity(boxes.len());
    for (i, b) in boxes.iter().enumerate() {
        let width_pt = (b.width_bp * TEX_PT_PER_BP).max(1.0);
        let size = if b.size_pt.is_finite() { b.size_pt.clamp(2.0, 400.0) } else { 11.0 };
        let refused = refusal(&b.source).is_some();
        let source = if refused { "" } else { b.source.trim_end_matches(['\n', '\r']) };
        let font = format!("\\fontsize{{{}}}{{{}}}\\selectfont", num(size), num(size * 1.2));
        let (open, close) = match b.mode {
            BoxMode::Text => (format!("\\setbox0=\\hbox{{\\begin{{minipage}}[t]{{{}pt}}{font}\n", num(width_pt)), "\n\\end{minipage}}\n"),
            BoxMode::Inline => (format!("\\setbox0=\\hbox{{{font}$\n"), "\n$}\n"),
            BoxMode::Display => (format!("\\setbox0=\\hbox{{{font}$\\displaystyle\n"), "\n$}\n"),
        };
        text.push_str(&open);
        line += 1;
        let first = line + 1;
        text.push_str(source);
        text.push_str(close);
        line += source.lines().count().max(1) as u32;
        lines.push(if refused { None } else { Some((first, line)) });
        text.push_str(&format!(
            "\\immediate\\write-1{{{METRICS}{i}:\\number\\ht0:\\number\\dp0:\\number\\wd0}}%\n\\begin{{preview}}\\box0\\end{{preview}}\n"
        ));
        line += 3;
    }
    text.push_str("\\end{document}\n");
    DeckDocument { text, lines }
}

/// A box's metrics read from the log, in TeX points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub height_pt: f64,
    pub depth_pt: f64,
    pub width_pt: f64,
}

/// The metrics of each box (by index) that the log records; the last record of a box wins.
pub fn metrics(log: &str, boxes: usize) -> Vec<Option<Metrics>> {
    let mut out = vec![None; boxes];
    // TeX breaks long log lines; the metrics lines are short, but join breaks at 79 columns anyway.
    for l in log.lines() {
        let Some(rest) = l.trim().strip_prefix(METRICS) else { continue };
        let mut it = rest.split(':').map(|p| p.trim().parse::<i64>());
        let (Some(Ok(i)), Some(Ok(ht)), Some(Ok(dp)), Some(Ok(wd))) = (it.next(), it.next(), it.next(), it.next()) else { continue };
        let Ok(i) = usize::try_from(i) else { continue };
        if let Some(slot) = out.get_mut(i) {
            *slot = Some(Metrics { height_pt: ht as f64 / SP_PER_PT, depth_pt: dp as f64 / SP_PER_PT, width_pt: wd as f64 / SP_PER_PT });
        }
    }
    out
}

/// The box (by index) and line within its source (from 1) of a line of the document.
pub fn box_of_line(doc: &DeckDocument, line: u32) -> Option<(usize, u32)> {
    doc.lines.iter().enumerate().find_map(|(i, r)| r.filter(|(a, b)| (*a..=*b).contains(&line)).map(|(a, _)| (i, line - a + 1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(source: &str) -> BoxSpec {
        BoxSpec { mode: BoxMode::Text, shape: 1, source: source.into(), width_bp: 300.0, size_pt: 11.0 }
    }

    #[test]
    fn each_source_line_maps_back_to_its_box() {
        let doc = deck_document("", &[spec("a\nb"), spec("c")]);
        let lines: Vec<&str> = doc.text.lines().collect();
        for (i, want) in [(0, "a"), (0, "b"), (1, "c")] {
            let (first, _) = doc.lines[i].unwrap_or_default();
            let at = (first..).take(3).find(|l| lines[(*l - 1) as usize] == want).unwrap_or(0);
            assert_eq!(box_of_line(&doc, at).map(|(b, _)| b), Some(i), "{want}");
        }
    }

    #[test]
    fn unbalanced_box_is_left_empty_and_the_rest_typeset() {
        let doc = deck_document("", &[spec("x}"), spec("y")]);
        assert!(doc.lines[0].is_none());
        assert!(doc.lines[1].is_some());
        assert!(!doc.text.contains("x}"));
        assert!(refusal("\\{ ok \\}").is_none());
        assert!(refusal("50\\% {").is_some());
    }

    #[test]
    fn metrics_lines_are_read_back() {
        let log = "noise\ndeckcraft-box:1:65536:131072:196608\n";
        let m = metrics(log, 2);
        assert!(m[0].is_none());
        let b = m[1].unwrap_or(Metrics { height_pt: 0.0, depth_pt: 0.0, width_pt: 0.0 });
        assert!(b.depth_pt > b.height_pt && b.width_pt > b.depth_pt);
    }
}
