//! Unicode mathematical alphanumerics (U+1D400–U+1D7FF and their older look-alikes such as ℝ, ℎ)
//! and Greek letters in LaTeX written as plain LaTeX: 𝑇 → `T`, 𝐀 → `\mathbf{A}`, 𝔼 → `\mathbb{E}`,
//! 𝛼 → `\alpha`. Office equations store their letters this way; LaTeX with the usual fonts can't
//! draw them, and a person editing the converted equation expects the plain form.

/// The style of a mathematical alphabet, as a LaTeX command (`""` for the default italic).
#[derive(Clone, Copy)]
enum Style {
    Italic,
    Bold,
    BoldItalic,
    Script,
    BoldScript,
    Fraktur,
    BoldFraktur,
    DoubleStruck,
    Sans,
    SansBold,
    SansItalic,
    SansBoldItalic,
    Mono,
}

impl Style {
    fn wrap(self, base: &str) -> String {
        let cmd = match self {
            Style::Italic => return base.to_owned(),
            Style::Bold => "\\mathbf",
            Style::BoldItalic => "\\boldsymbol",
            Style::Script | Style::BoldScript => "\\mathcal",
            Style::Fraktur | Style::BoldFraktur => "\\mathfrak",
            Style::DoubleStruck => "\\mathbb",
            Style::Sans | Style::SansBold => "\\mathsf",
            Style::SansItalic | Style::SansBoldItalic => "\\mathsf",
            Style::Mono => "\\mathtt",
        };
        format!("{cmd}{{{base}}}")
    }
}

/// The Latin alphabets of the block, in order, each 52 letters (A–Z then a–z) from its start.
const LATIN: [(u32, Style); 13] = [
    (0x1D400, Style::Bold),
    (0x1D434, Style::Italic),
    (0x1D468, Style::BoldItalic),
    (0x1D49C, Style::Script),
    (0x1D4D0, Style::BoldScript),
    (0x1D504, Style::Fraktur),
    (0x1D538, Style::DoubleStruck),
    (0x1D56C, Style::BoldFraktur),
    (0x1D5A0, Style::Sans),
    (0x1D5D4, Style::SansBold),
    (0x1D608, Style::SansItalic),
    (0x1D63C, Style::SansBoldItalic),
    (0x1D670, Style::Mono),
];

/// The Greek alphabets of the block, each 58 symbols from its start.
const GREEK: [(u32, Style); 5] =
    [(0x1D6A8, Style::Bold), (0x1D6E2, Style::Italic), (0x1D71C, Style::BoldItalic), (0x1D756, Style::SansBold), (0x1D790, Style::SansBoldItalic)];

/// The 58 symbols of a Greek mathematical alphabet, as LaTeX.
const GREEK_NAMES: [&str; 58] = [
    "A",
    "B",
    "\\Gamma",
    "\\Delta",
    "E",
    "Z",
    "H",
    "\\Theta",
    "I",
    "K",
    "\\Lambda",
    "M",
    "N",
    "\\Xi",
    "O",
    "\\Pi",
    "P",
    "\\Theta",
    "\\Sigma",
    "T",
    "\\Upsilon",
    "\\Phi",
    "X",
    "\\Psi",
    "\\Omega",
    "\\nabla",
    "\\alpha",
    "\\beta",
    "\\gamma",
    "\\delta",
    "\\varepsilon",
    "\\zeta",
    "\\eta",
    "\\theta",
    "\\iota",
    "\\kappa",
    "\\lambda",
    "\\mu",
    "\\nu",
    "\\xi",
    "o",
    "\\pi",
    "\\rho",
    "\\varsigma",
    "\\sigma",
    "\\tau",
    "\\upsilon",
    "\\varphi",
    "\\chi",
    "\\psi",
    "\\omega",
    "\\partial",
    "\\epsilon",
    "\\vartheta",
    "\\varkappa",
    "\\phi",
    "\\varrho",
    "\\varpi",
];

/// Digit alphabets: bold, double-struck, sans, sans bold, monospace (10 each).
const DIGITS: [(u32, Style); 5] =
    [(0x1D7CE, Style::Bold), (0x1D7D8, Style::DoubleStruck), (0x1D7E2, Style::Sans), (0x1D7EC, Style::SansBold), (0x1D7F6, Style::Mono)];

/// Letterlike symbols that stand in the gaps of the alphabets above, and plain Greek letters.
fn letterlike(c: char) -> Option<String> {
    let s = match c {
        'ℎ' => "h",
        'ℝ' => "\\mathbb{R}",
        'ℕ' => "\\mathbb{N}",
        'ℤ' => "\\mathbb{Z}",
        'ℚ' => "\\mathbb{Q}",
        'ℂ' => "\\mathbb{C}",
        'ℙ' => "\\mathbb{P}",
        'ℍ' => "\\mathbb{H}",
        'ℬ' => "\\mathcal{B}",
        'ℰ' => "\\mathcal{E}",
        'ℱ' => "\\mathcal{F}",
        'ℋ' => "\\mathcal{H}",
        'ℐ' => "\\mathcal{I}",
        'ℒ' => "\\mathcal{L}",
        'ℳ' => "\\mathcal{M}",
        'ℛ' => "\\mathcal{R}",
        'ℯ' => "e",
        'ℊ' => "g",
        'ℴ' => "o",
        'ℭ' => "\\mathfrak{C}",
        'ℌ' => "\\mathfrak{H}",
        'ℑ' => "\\mathfrak{I}",
        'ℜ' => "\\mathfrak{R}",
        'ℨ' => "\\mathfrak{Z}",
        'ı' => "\\imath",
        'ȷ' => "\\jmath",
        'ℓ' => "\\ell",
        '∞' => "\\infty",
        '−' => "-",
        _ => {
            // Plain Greek letters.
            let u = c as u32;
            if (0x391..=0x3A9).contains(&u) {
                return Some(GREEK_NAMES[(u - 0x391) as usize].to_owned());
            }
            if (0x3B1..=0x3C9).contains(&u) {
                return Some(GREEK_NAMES[26 + (u - 0x3B1) as usize].to_owned());
            }
            match c {
                'ϵ' => "\\epsilon",
                'ϑ' => "\\vartheta",
                'ϕ' => "\\phi",
                'ϱ' => "\\varrho",
                'ϖ' => "\\varpi",
                'ϰ' => "\\varkappa",
                _ => return None,
            }
        }
    };
    Some(s.to_owned())
}

/// Mathematical symbols outside ASCII, as LaTeX commands (the fonts of a default LaTeX math
/// setup don't have the characters).
fn symbol(c: char) -> Option<&'static str> {
    Some(match c {
        '⪰' => "\\succeq",
        '⪯' => "\\preceq",
        '≻' => "\\succ",
        '≺' => "\\prec",
        '≽' => "\\succcurlyeq",
        '≼' => "\\preccurlyeq",
        '≥' => "\\ge",
        '≤' => "\\le",
        '⩾' => "\\geqslant",
        '⩽' => "\\leqslant",
        '≠' => "\\neq",
        '≈' => "\\approx",
        '≡' => "\\equiv",
        '∼' => "\\sim",
        '≃' => "\\simeq",
        '≅' => "\\cong",
        '∝' => "\\propto",
        '≪' => "\\ll",
        '≫' => "\\gg",
        '≜' => "\\triangleq",
        '∈' => "\\in",
        '∉' => "\\notin",
        '∋' => "\\ni",
        '⊂' => "\\subset",
        '⊆' => "\\subseteq",
        '⊃' => "\\supset",
        '⊇' => "\\supseteq",
        '⊊' => "\\subsetneq",
        '∪' => "\\cup",
        '∩' => "\\cap",
        '⋃' => "\\bigcup",
        '⋂' => "\\bigcap",
        '∖' => "\\setminus",
        '∅' => "\\emptyset",
        '∀' => "\\forall",
        '∃' => "\\exists",
        '∄' => "\\nexists",
        '¬' => "\\neg",
        '∧' => "\\wedge",
        '∨' => "\\vee",
        '⇒' => "\\Rightarrow",
        '⇐' => "\\Leftarrow",
        '⇔' => "\\Leftrightarrow",
        '⟹' => "\\Longrightarrow",
        '⟸' => "\\Longleftarrow",
        '⟺' => "\\iff",
        '→' => "\\to",
        '←' => "\\leftarrow",
        '↔' => "\\leftrightarrow",
        '↦' => "\\mapsto",
        '⟶' => "\\longrightarrow",
        '↑' => "\\uparrow",
        '↓' => "\\downarrow",
        '∂' => "\\partial",
        '∇' => "\\nabla",
        '±' => "\\pm",
        '∓' => "\\mp",
        '×' => "\\times",
        '÷' => "\\div",
        '·' | '⋅' => "\\cdot",
        '∘' => "\\circ",
        '∗' => "\\ast",
        '⋆' => "\\star",
        '†' => "\\dagger",
        '⊗' => "\\otimes",
        '⊕' => "\\oplus",
        '⊙' => "\\odot",
        '⊤' => "\\top",
        '⊥' => "\\perp",
        '⊢' => "\\vdash",
        '⊨' => "\\models",
        '…' => "\\ldots",
        '⋯' => "\\cdots",
        '⋮' => "\\vdots",
        '⋱' => "\\ddots",
        '∑' => "\\sum",
        '∏' => "\\prod",
        '∫' => "\\int",
        '∬' => "\\iint",
        '∮' => "\\oint",
        '√' => "\\surd",
        '⟨' | '〈' => "\\langle",
        '⟩' | '〉' => "\\rangle",
        '⌈' => "\\lceil",
        '⌉' => "\\rceil",
        '⌊' => "\\lfloor",
        '⌋' => "\\rfloor",
        '‖' | '∥' => "\\|",
        '∣' => "\\mid",
        'ℵ' => "\\aleph",
        '′' => "'",
        '″' => "''",
        '°' => "^{\\circ}",
        _ => return None,
    })
}

/// The LaTeX of one character, when it needs one.
fn char_latex(c: char) -> Option<String> {
    if let Some(s) = symbol(c) {
        return Some(s.to_owned());
    }
    let u = c as u32;
    for (start, style) in LATIN {
        if (start..start + 52).contains(&u) {
            let i = u - start;
            let base = if i < 26 { (b'A' + i as u8) as char } else { (b'a' + (i - 26) as u8) as char };
            return Some(style.wrap(&base.to_string()));
        }
    }
    for (start, style) in GREEK {
        if (start..start + 58).contains(&u) {
            let name = GREEK_NAMES[(u - start) as usize];
            // Bold Greek is \boldsymbol, as \mathbf leaves lowercase Greek alone.
            return Some(match style {
                Style::Italic => name.to_owned(),
                Style::Bold | Style::BoldItalic | Style::SansBold | Style::SansBoldItalic => format!("\\boldsymbol{{{name}}}"),
                _ => name.to_owned(),
            });
        }
    }
    for (start, style) in DIGITS {
        if (start..start + 10).contains(&u) {
            return Some(style.wrap(&((b'0' + (u - start) as u8) as char).to_string()));
        }
    }
    letterlike(c)
}

/// `latex` with its Unicode mathematical letters, Greek and look-alikes as plain LaTeX. A
/// command name that follows another is kept apart from the letter after it.
pub fn plain(latex: &str) -> String {
    let mut out = String::with_capacity(latex.len());
    let mut chars = latex.chars().peekable();
    while let Some(c) = chars.next() {
        match char_latex(c) {
            Some(s) => {
                out.push_str(&s);
                // `\alpha` followed by a letter would read as one command: `\alpha x`, not `\alphax`.
                if s.starts_with('\\')
                    && s.chars().last().is_some_and(|l| l.is_ascii_alphabetic())
                    && chars.peek().is_some_and(|n| n.is_ascii_alphanumeric() || char_latex(*n).is_some_and(|t| !t.starts_with('\\')))
                {
                    out.push(' ');
                }
            }
            None => out.push(c),
        }
    }
    out
}

/// Where a command `name` (with its backslash) stands in `s` as a whole word.
fn command_at(s: &str, i: usize, name: &str) -> bool {
    s[i..].starts_with(name) && !s[i + name.len()..].chars().next().is_some_and(|c| c.is_ascii_alphabetic())
}

/// The length of the delimiter after `\left` or `\right` at byte `i` (`(`, `\{`, `\langle`, `.`…).
fn delimiter_len(s: &str, i: usize) -> usize {
    let rest = &s[i..];
    let mut chars = rest.char_indices();
    match chars.next() {
        Some((_, '\\')) => {
            let name: usize = rest[1..].chars().take_while(char::is_ascii_alphabetic).map(char::len_utf8).sum();
            if name == 0 { 1 + rest[1..].chars().next().map_or(0, char::len_utf8) } else { 1 + name }
        }
        Some((_, c)) => c.len_utf8(),
        None => 0,
    }
}

/// Converted LaTeX as a person writes it: `∥…∥` norms as `\|`, and `\left(`…`\right)` around
/// contents that are not taller than a line (no fraction, sum, integral, root or matrix) as plain
/// delimiters, which sit closer to what precedes them (`f(x)`, not `f (x)`).
pub fn tidy(latex: &str) -> String {
    // A separator that is not a delimiter (`(a, b)` brackets) is the plain character.
    let latex = &latex.replace("\\middle,", ",").replace("\\middle;", ";").replace("\\middle:", ":");
    // Norms.
    let mut s = String::with_capacity(latex.len());
    let mut i = 0;
    while i < latex.len() {
        if command_at(latex, i, "\\parallel") {
            s.push_str("\\|");
            i += "\\parallel".len();
            if latex[i..].starts_with(' ') {
                i += 1;
            }
            continue;
        }
        let c = latex[i..].chars().next().map_or(1, char::len_utf8);
        s.push_str(&latex[i..i + c]);
        i += c;
    }
    // \left … \right pairs.
    let mut marks: Vec<(usize, bool, usize)> = Vec::new(); // (byte, is_left, keyword+delimiter length)
    let mut i = 0;
    while i < s.len() {
        if command_at(&s, i, "\\left") {
            let d = delimiter_len(&s, i + 5);
            marks.push((i, true, 5 + d));
            i += 5 + d;
        } else if command_at(&s, i, "\\right") {
            let d = delimiter_len(&s, i + 6);
            marks.push((i, false, 6 + d));
            i += 6 + d;
        } else {
            i += s[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    const TALL: [&str; 12] =
        ["\\frac", "\\dfrac", "\\tfrac", "\\sum", "\\int", "\\oint", "\\prod", "\\begin", "\\binom", "\\sqrt", "\\matrix", "\\over"];
    let mut stack: Vec<usize> = Vec::new();
    let mut simplify: Vec<(usize, usize)> = Vec::new(); // indices into marks
    for (k, &(at, left, len)) in marks.iter().enumerate() {
        if left {
            stack.push(k);
        } else if let Some(open) = stack.pop() {
            let inner = &s[marks[open].0 + marks[open].2..at];
            let _ = len;
            // `\middle` needs its `\left` and `\right`.
            if !TALL.iter().any(|t| inner.contains(t)) && !inner.contains("\\middle") {
                simplify.push((open, k));
            }
        }
    }
    if simplify.is_empty() || !stack.is_empty() {
        return accents(&s);
    }
    // Rewrite: drop the keyword of each simplified mark, and a `.` delimiter altogether.
    let mut drop: Vec<(usize, usize)> = Vec::new(); // byte ranges to remove
    for (a, b) in simplify {
        for k in [a, b] {
            let (at, left, len) = marks[k];
            let kw = if left { 5 } else { 6 };
            let delim = &s[at + kw..at + len];
            drop.push(if delim == "." { (at, at + len) } else { (at, at + kw) });
        }
    }
    drop.sort();
    let mut out = String::with_capacity(s.len());
    let mut last = 0;
    for (a, b) in drop {
        out.push_str(&s[last..a]);
        last = b;
    }
    out.push_str(&s[last..]);
    accents(&out)
}

/// Accents written as `\overset{˙}{x}` become `\dot{x}` (and so on); a command alone in `\mathrm`
/// (`\mathrm{\theta }`) stands on its own; `\nbsp` (not a LaTeX command) is a tie, `~`.
fn accents(s: &str) -> String {
    const ACCENTS: [(&str, &str); 14] = [
        ("˙", "\\dot"),
        ("\u{307}", "\\dot"),
        ("¨", "\\ddot"),
        ("\u{308}", "\\ddot"),
        ("^", "\\hat"),
        ("ˆ", "\\hat"),
        ("\u{302}", "\\hat"),
        ("~", "\\tilde"),
        ("˜", "\\tilde"),
        ("\u{303}", "\\tilde"),
        ("¯", "\\bar"),
        ("\u{304}", "\\bar"),
        ("→", "\\vec"),
        ("\u{20D7}", "\\vec"),
    ];
    let mut out = s.replace("\\nbsp", "~");
    for (mark, cmd) in ACCENTS {
        out = out.replace(&format!("\\overset{{{mark}}}"), cmd);
    }
    // `\mathrm{\theta }` → `\theta`: Greek in math is upright or italic by its own command.
    let mut tidy = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(i) = rest.find("\\mathrm{\\") {
        tidy.push_str(&rest[..i]);
        let inner = &rest[i + "\\mathrm{".len()..];
        let name_len = 1 + inner[1..].chars().take_while(char::is_ascii_alphabetic).count();
        let after = inner[name_len..].trim_start();
        if name_len > 1 && after.starts_with('}') {
            tidy.push_str(&inner[..name_len]);
            let close = inner.len() - after.len() + 1;
            rest = &inner[close..];
            if rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                tidy.push(' ');
            }
        } else {
            tidy.push_str("\\mathrm{");
            rest = inner;
        }
    }
    tidy.push_str(rest);
    tidy
}

#[cfg(test)]
mod tests {
    use super::{plain, tidy};

    #[test]
    fn converted_latex_is_tidied() {
        assert_eq!(tidy("\\parallel f\\left(x\\right)-f\\left(y\\right)\\parallel \\le L"), "\\|f(x)-f(y)\\|\\le L");
        assert_eq!(tidy("\\left(\\frac{a}{b}\\right)"), "\\left(\\frac{a}{b}\\right)", "a fraction keeps its tall delimiters");
        assert_eq!(tidy("\\left. x \\right|"), " x |");
        assert_eq!(tidy("\\leftarrow x"), "\\leftarrow x", "\\leftarrow is not \\left");
        assert_eq!(tidy("\\overset{˙}{\\mathrm{\\theta }}"), "\\dot{\\theta}");
        assert_eq!(tidy("\\left(C\\middle|A\\right)"), "\\left(C\\middle|A\\right)", "a separator keeps the brackets' \\left and \\right");
        assert_eq!(tidy("\\left(C\\middle,A\\right)"), "(C,A)", "a comma is no delimiter");
        assert_eq!(super::plain("P⪰0, x∈A⊆B"), "P\\succeq 0, x\\in A\\subseteq B");
        assert_eq!(tidy("\\overset{¨}{\\theta}(t)"), "\\ddot{\\theta}(t)");
        assert_eq!(tidy("\\mathcal{N}(0,\\nbsp \\mathrm{\\Delta })"), "\\mathcal{N}(0,~ \\Delta)");
    }

    #[test]
    fn office_letters_become_plain_latex() {
        assert_eq!(plain("[0,𝑇)"), "[0,T)");
        assert_eq!(plain("𝑓(𝑥)−𝑓(𝑦)"), "f(x)-f(y)");
        assert_eq!(plain("𝐀𝐱"), "\\mathbf{A}\\mathbf{x}");
        assert_eq!(plain("𝔼[ℝ]"), "\\mathbb{E}[\\mathbb{R}]");
        assert_eq!(plain("𝛼𝑥"), "\\alpha x");
        assert_eq!(plain("ℎ𝜋"), "h\\pi");
        assert_eq!(plain("\\frac{a}{b}"), "\\frac{a}{b}", "LaTeX is left as it is");
    }
}
