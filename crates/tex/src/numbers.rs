//! Equation numbers and labels across a deck, as LaTeX numbers `equation`s: displayed equations
//! that have a `\label` (or are marked numbered) get 1, 2, 3… in slide order, then in each slide's
//! shape order (back to front), paragraph and character order. `\nonumber` or `\notag` takes an
//! equation out. A `\ref{label}` shows the number of the equation with that label.

use std::collections::HashMap;

use deckcraft_model::Presentation;
use deckcraft_model::text::RunKind;

/// The numbers of a deck's equations.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EqNumbers {
    /// By (shape id, paragraph, character) of the equation.
    pub by_place: HashMap<(u32, usize, usize), u32>,
    /// By `\label`.
    pub by_label: HashMap<String, u32>,
}

/// The argument of the first `\label{…}` in `latex`.
pub fn label_of(latex: &str) -> Option<String> {
    let i = latex.find("\\label{")? + "\\label{".len();
    let rest = &latex[i..];
    let end = rest.find('}')?;
    let label = rest[..end].trim();
    (!label.is_empty()).then(|| label.to_owned())
}

/// Whether `latex` asks not to be numbered (`\nonumber`, `\notag`).
pub fn unnumbered(latex: &str) -> bool {
    latex.contains("\\nonumber") || latex.contains("\\notag")
}

/// `latex` without its `\label{…}`, `\nonumber` and `\notag`, which are about numbering, not
/// about what the formula looks like.
pub fn strip_numbering(latex: &str) -> String {
    let mut out = latex.to_owned();
    while let Some(i) = out.find("\\label{") {
        let end = out[i..].find('}').map_or(out.len(), |e| i + e + 1);
        out.replace_range(i..end, "");
    }
    out.replace("\\nonumber", "").replace("\\notag", "")
}

/// Whether an equation of kind `display`/`numbered` with source `latex` carries a number.
pub fn is_numbered(latex: &str, display: bool, numbered: bool) -> bool {
    display && (numbered || label_of(latex).is_some()) && !unnumbered(latex)
}

/// The numbers of every numbered equation of the deck, and of every label.
pub fn equation_numbers(deck: &Presentation) -> EqNumbers {
    let mut out = EqNumbers::default();
    let mut n = 0;
    for slide in &deck.slides {
        deckcraft_model::walk(&slide.shapes, &mut |sh, _| {
            let Some(body) = sh.text.as_ref() else { return };
            for (pi, p) in body.paragraphs.iter().enumerate() {
                let mut ch = 0;
                for r in &p.runs {
                    if let RunKind::Equation { latex, display, numbered } = &r.kind
                        && is_numbered(latex, *display, *numbered)
                    {
                        n += 1;
                        out.by_place.insert((sh.id.0, pi, ch), n);
                        if let Some(label) = label_of(latex) {
                            out.by_label.entry(label).or_insert(n);
                        }
                    }
                    ch += r.char_len();
                }
            }
        });
    }
    out
}

/// A digest of the deck's numbering, which changes whenever a number or a label's number does:
/// drawn slides whose own content did not change still show other slides' numbers. Kept per
/// presentation (by address and slide count), so asking every frame costs nothing.
pub fn signature(deck: &Presentation) -> u64 {
    use std::hash::{Hash, Hasher};
    use std::sync::Mutex;
    static LAST: Mutex<Option<(usize, usize, u64)>> = Mutex::new(None);
    let key = (std::ptr::from_ref(deck) as usize, deck.slides.len());
    if let Ok(last) = LAST.lock()
        && let Some((a, n, sig)) = *last
        && (a, n) == key
    {
        return sig;
    }
    let numbers = equation_numbers(deck);
    let mut places: Vec<_> = numbers.by_place.iter().collect();
    places.sort();
    let mut labels: Vec<_> = numbers.by_label.iter().collect();
    labels.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    places.hash(&mut h);
    labels.hash(&mut h);
    let sig = h.finish();
    if let Ok(mut last) = LAST.lock() {
        *last = Some((key.0, key.1, sig));
    }
    sig
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_numbering_marks_are_read_and_stripped() {
        assert_eq!(label_of("A x \\label{eq:a} = 0").as_deref(), Some("eq:a"));
        assert_eq!(label_of("x"), None);
        assert_eq!(strip_numbering("A \\label{eq:a}x\\nonumber"), "A x");
        assert!(is_numbered("x\\label{a}", true, false));
        assert!(is_numbered("x", true, true));
        assert!(!is_numbered("x\\label{a}", false, false), "inline equations are not numbered");
        assert!(!is_numbered("x\\label{a}\\notag", true, true));
    }
}
