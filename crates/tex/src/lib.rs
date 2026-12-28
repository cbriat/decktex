//! DeckCraft's LaTeX text boxes.
//!
//! A text box whose [`TextBody::latex`](deckcraft_model::TextBody::latex) is set is typeset by
//! TeX (retex) as a whole: its paragraphs, mathematics, numbering and references. DeckCraft owns
//! the box's place, width and size; TeX owns everything inside it.
//!
//! The deck's boxes are typeset together, in slide order, in one document ([`document`]), by a
//! background service ([`request`]) that keeps the last result of every box. Drawing code asks
//! for a box with [`lookup`]: it gets the result of the box's current source, or the previous
//! result while the new one is being typeset (so the slide does not flicker), and the messages
//! TeX gave. [`generation`] changes whenever results arrive, for caches of drawn slides.
//!
//! On the desktop the engine runs in a worker process: the application's own executable, started
//! again, which must call [`worker_entry`] first in `main`. The browser build has no engine yet
//! and says so in every box's messages.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod document;
pub mod fonts;
pub mod numbers;
pub mod vector;

#[cfg(not(target_arch = "wasm32"))]
mod service;
#[cfg(target_arch = "wasm32")]
#[path = "service_wasm.rs"]
mod service;

use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use deckcraft_model::{LatexText, Presentation, Shape};

pub use document::{BoxMode, BoxSpec, DEFAULT_PREAMBLE, SANS_PREAMBLE, TEX_PT_PER_BP};
pub use vector::{TexBox, TexItem, TexPaint};

/// A box's default text insets, in PostScript points (as DrawingML's: 7.2 left and right, 3.6 top
/// and bottom).
const INSET_LR: f64 = 7.2;
const INSET_TB: f64 = 3.6;

/// Where a LaTeX box's text area starts in the shape (its left and top insets) and how wide it is,
/// in PostScript points. Typesetting and drawing both use this, so TeX's line width is the width
/// the box is drawn at.
pub fn text_area(shape: &Shape) -> Option<(f64, f64, f64)> {
    let body = shape.text.as_ref()?;
    body.latex.as_ref()?;
    let x = shape.xfrm.as_ref()?;
    let bp = &body.body;
    let l = bp.inset_l.unwrap_or(INSET_LR);
    let r = bp.inset_r.unwrap_or(INSET_LR);
    let t = bp.inset_t.unwrap_or(INSET_TB);
    Some((l, t, (x.w - l - r).max(1.0)))
}

/// The vertical space a box's insets take, in PostScript points.
pub fn vertical_insets(shape: &Shape) -> f64 {
    let Some(body) = shape.text.as_ref() else { return 2.0 * INSET_TB };
    body.body.inset_t.unwrap_or(INSET_TB) + body.body.inset_b.unwrap_or(INSET_TB)
}

/// What identifies a box's typeset result apart from the rest of the deck: its source, size and
/// width. The deck's preamble is tracked by the service.
pub fn box_key(latex: &LatexText, width_bp: f64) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    latex.source.hash(&mut h);
    latex.size().to_bits().hash(&mut h);
    // Widths that round to the same 1/100 pt typeset the same.
    ((width_bp * 100.0).round() as i64).hash(&mut h);
    h.finish()
}

/// The preamble the deck's LaTeX is set with, on the slides and in its export alike: its own,
/// else beamer's with the mathematics of its body font (sans-serif for a sans-serif font, as beamer
/// sets it, serif otherwise).
pub fn preamble(deck: &Presentation) -> &str {
    equation_preamble(deck, body_is_sans(deck))
}

/// The preamble the deck's LaTeX boxes are typeset with: [`preamble`], with the deck's body font
/// set as the `.tex` export sets it ([`fonts::preamble`]) when the deck has no preamble of its own,
/// so a box's text is in the same typeface on the slide and in the export.
pub fn box_preamble(deck: &Presentation) -> String {
    let base = preamble(deck);
    let own = deck.latex.as_ref().is_some_and(|l| !l.preamble.trim().is_empty());
    let body = deck.masters.first().map(|m| m.theme.fonts.minor.latin.as_str()).unwrap_or_default();
    if own || base.contains("fontspec") || fonts::is_latin_modern(body) {
        return base.to_owned();
    }
    format!("{}\n{}", base.trim_end(), fonts::preamble(body, &[]))
}

/// Whether the deck's body font (its first master's minor font) is sans-serif; a deck without
/// masters counts as sans-serif, as beamer's default.
pub fn body_is_sans(deck: &Presentation) -> bool {
    deck.masters.first().is_none_or(|m| is_sans_family(&m.theme.fonts.minor.latin))
}

/// The preamble an equation is typeset with: the deck's own, else beamer's sans-serif mathematics
/// for an equation in sans-serif text and LaTeX's serif mathematics otherwise.
pub fn equation_preamble(deck: &Presentation, sans: bool) -> &str {
    match &deck.latex {
        Some(l) if !l.preamble.trim().is_empty() => &l.preamble,
        _ if sans => SANS_PREAMBLE,
        _ => DEFAULT_PREAMBLE,
    }
}

/// Whether a font family is sans-serif, as far as its equations go: families named as serif
/// faces (Roman, Serif, Times, Georgia…) are not; any other family is.
pub fn is_sans_family(family: &str) -> bool {
    let f = family.to_ascii_lowercase();
    if ["sans", "gothic", "grotesk", "grotesque", "helvetica", "arial", "avenir", "futura"].iter().any(|k| f.contains(k)) {
        return true;
    }
    const SERIF: &[&str] = &[
        "roman",
        "serif",
        "times",
        "georgia",
        "cambria",
        "garamond",
        "palatino",
        "pagella",
        "termes",
        "bonum",
        "schola",
        "merriweather",
        "playfair",
        "baskerville",
        "caslon",
        "minion",
        "charter",
        "libertin",
        "book",
        "century",
        "bodoni",
        "didot",
        "caladea",
        "tinos",
        "liberation serif",
        "crimson",
        "spectral",
        "lora",
        "source serif",
        "pt serif",
    ];
    !SERIF.iter().any(|s| f.contains(s))
}

/// Every LaTeX box of the deck in typesetting order: slides in order, shapes back to front.
pub fn boxes(deck: &Presentation) -> Vec<BoxSpec> {
    let mut out = Vec::new();
    for slide in &deck.slides {
        deckcraft_model::walk(&slide.shapes, &mut |s, _| {
            if let (Some(latex), Some((_, _, width_bp))) = (s.text.as_ref().and_then(|b| b.latex.as_ref()), text_area(s)) {
                out.push(BoxSpec { mode: document::BoxMode::Text, shape: s.id.0, source: latex.source.clone(), width_bp, size_pt: latex.size() });
            }
        });
    }
    out
}

/// A message TeX gave about a box.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub error: bool,
    /// The line in the box's source, from 1.
    pub line: Option<u32>,
    pub text: String,
}

/// What [`lookup`] knows about a box.
#[derive(Clone, Debug)]
pub enum Lookup {
    /// Typeset from its current source.
    Current(Arc<TexBox>, Arc<[Message]>),
    /// Typeset from an earlier source; the current one is on its way.
    Previous(Arc<TexBox>, Arc<[Message]>),
    /// Not typeset yet.
    Pending,
    /// Its current source did not typeset: the last good result, if any, and why.
    Failed(Option<Arc<TexBox>>, Arc<[Message]>),
}

impl Lookup {
    pub fn tex(&self) -> Option<&Arc<TexBox>> {
        match self {
            Lookup::Current(t, _) | Lookup::Previous(t, _) | Lookup::Failed(Some(t), _) => Some(t),
            _ => None,
        }
    }
    pub fn messages(&self) -> &[Message] {
        match self {
            Lookup::Current(_, m) | Lookup::Previous(_, m) | Lookup::Failed(_, m) => m,
            Lookup::Pending => &[],
        }
    }
}

/// Ask for the deck's boxes to be typeset. Cheap when nothing changed since the last request;
/// otherwise the document is handed to the background service, replacing a request it has not
/// finished.
pub fn request(deck: &Presentation) {
    let boxes = boxes(deck);
    if boxes.is_empty() {
        return;
    }
    service::request(box_preamble(deck), boxes);
}

/// The result for the box of shape `shape` whose current source, size and width give `key`
/// ([`box_key`]).
pub fn lookup(shape: u32, key: u64) -> Lookup {
    service::lookup(shape, key)
}

/// The result for a LaTeX box shape, or `None` for a shape that is not one.
pub fn lookup_shape(shape: &Shape) -> Option<Lookup> {
    let latex = shape.text.as_ref()?.latex.as_ref()?;
    let (_, _, width) = text_area(shape)?;
    Some(lookup(shape.id.0, box_key(latex, width)))
}

/// The messages of the last typesetting of a box, whatever its source then.
pub fn messages(shape: u32) -> Option<Arc<[Message]>> {
    service::messages(shape)
}

/// Whether the service is typesetting or has a request waiting.
pub fn busy() -> bool {
    service::busy()
}

/// What [`equation`] knows about an equation.
#[derive(Clone, Debug)]
pub enum EqLookup {
    Typeset(Arc<TexBox>, Arc<[Message]>),
    Pending,
    Failed(Arc<[Message]>),
}

impl EqLookup {
    pub fn tex(&self) -> Option<&Arc<TexBox>> {
        match self {
            EqLookup::Typeset(t, _) => Some(t),
            _ => None,
        }
    }
    pub fn messages(&self) -> &[Message] {
        match self {
            EqLookup::Typeset(_, m) | EqLookup::Failed(m) => m,
            EqLookup::Pending => &[],
        }
    }
}

/// An equation in the line (`$…$`) or displayed (`$$…$$`) at `size_pt` (TeX points), typeset with
/// the deck's `preamble`: its result, or `Pending` while it is typeset (asking for it the first
/// time queues it; [`generation`] changes when it arrives).
pub fn equation(preamble: &str, latex: &str, size_pt: f64, display: bool) -> EqLookup {
    // (`preamble`: see [`equation_preamble`].) Labels and \nonumber are not drawn.
    let latex = numbers::strip_numbering(latex);
    // An empty equation is a small empty frame: something to see and to double-click.
    let latex = if latex.trim().is_empty() { EMPTY_EQUATION.to_owned() } else { latex };
    service::equation(preamble, &latex, size_pt, display)
}

/// What an equation with no LaTeX shows (plain LaTeX, so any preamble typesets it).
const EMPTY_EQUATION: &str = "\\fbox{\\phantom{x}}";

/// Typesets a whole LaTeX document `main`, with `files` (plain names) beside it, to PDF: the PDF
/// or TeX's first errors. Blocks until TeX is done.
pub fn compile_pdf(main: &str, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    service::compile_pdf(main, files)
}

/// Changes whenever new results arrive.
pub fn generation() -> u64 {
    service::generation()
}

/// Wait until the service has nothing left to typeset, at most `timeout`. `true` when idle.
pub fn wait_idle(timeout: Duration) -> bool {
    service::wait_idle(timeout)
}

/// Called (from the service's thread) whenever new results arrive, e.g. to repaint a window.
pub fn set_notify(f: impl Fn() + Send + Sync + 'static) {
    service::set_notify(Arc::new(f));
}

/// The Latin Modern font files (text and mathematics) of the TeX installation, for DeckCraft's
/// own text, so that text and equations share their fonts. Empty without TeX Live.
#[cfg(not(target_arch = "wasm32"))]
pub fn latin_modern_fonts() -> Vec<std::path::PathBuf> {
    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(out) = std::process::Command::new("kpsewhich").args(["-var-value", "TEXMFDIST"]).output() {
        let dir = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !dir.is_empty() {
            roots.push(std::path::PathBuf::from(dir));
        }
    }
    if roots.is_empty()
        && let Ok(entries) = std::fs::read_dir("/usr/local/texlive")
    {
        let mut years: Vec<_> = entries.flatten().map(|e| e.path().join("texmf-dist")).filter(|p| p.is_dir()).collect();
        years.sort();
        roots.extend(years.pop());
    }
    let mut out = Vec::new();
    for root in roots {
        for sub in ["fonts/opentype/public/lm", "fonts/opentype/public/lm-math"] {
            if let Ok(entries) = std::fs::read_dir(root.join(sub)) {
                // The 10 pt designs, which LaTeX sets its text in; the other optical sizes would
                // register under the same family and could stand in for them.
                let wanted =
                    |name: &str| ["lmroman10-", "lmsans10-", "lmmono10-"].iter().any(|p| name.starts_with(p)) || name == "latinmodern-math.otf";
                out.extend(
                    entries
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| p.extension().is_some_and(|x| x == "otf") && p.file_name().and_then(|n| n.to_str()).is_some_and(wanted)),
                );
            }
        }
    }
    out.sort();
    out
}

/// The browser build has no TeX installation.
#[cfg(target_arch = "wasm32")]
pub fn latin_modern_fonts() -> Vec<std::path::PathBuf> {
    Vec::new()
}

/// The bytes of [`latin_modern_fonts`], for the font database. Files that cannot be read are
/// left out.
pub fn latin_modern_font_data() -> Vec<Vec<u8>> {
    latin_modern_fonts().into_iter().filter_map(|p| std::fs::read(p).ok()).collect()
}

/// LaTeX's serif text family (beamer's `\usefonttheme{serif}`).
pub const SERIF_FAMILY: &str = "Latin Modern Roman";
/// beamer's default text family.
pub const SANS_FAMILY: &str = "Latin Modern Sans";

/// The worker process's entry: call first in `main`. `Some(code)` means this process is a worker
/// that has finished; exit with that code.
pub fn worker_entry() -> Option<std::process::ExitCode> {
    service::worker_entry()
}

#[cfg(test)]
mod family_tests {
    #[test]
    fn serif_and_sans_families_are_told_apart() {
        for sans in ["Latin Modern Sans", "Inter", "Open Sans", "Helvetica", "Arial", "Liberation Sans", "Franklin Gothic Book", "Century Gothic"] {
            assert!(super::is_sans_family(sans), "{sans}");
        }
        for serif in
            ["Latin Modern Roman", "Times New Roman", "Georgia", "Merriweather", "Liberation Serif", "TeX Gyre Pagella", "Century Schoolbook"]
        {
            assert!(!super::is_sans_family(serif), "{serif}");
        }
    }
}
