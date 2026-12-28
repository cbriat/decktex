//! The deck's typefaces in LaTeX with fontspec, as the `.tex` export writes them and the deck's
//! LaTeX boxes are typeset with ([`crate::box_preamble`]), so both set the same fonts.

use std::fmt::Write as _;

/// `i` as letters for a macro name: A…Z, AA, AB…
pub fn letters(i: usize) -> String {
    let mut i = i;
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (i % 26) as u8);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// Whether LaTeX's own Latin Modern (`lmodern`) already sets `family`.
pub fn is_latin_modern(family: &str) -> bool {
    let f = family.to_ascii_lowercase();
    f.is_empty() || f.starts_with("latin modern") || f.starts_with("lm ") || f == "lmodern"
}

/// The preamble lines that set the deck's typefaces with fontspec: body text in `body`, and
/// `\dcfontA`… for the other families runs use. Each family, or else one of the stand-ins
/// DeckCraft draws it with, is used only if it is installed; pdfLaTeX keeps Latin Modern.
pub fn preamble(body: &str, others: &[String]) -> String {
    // Each step tries a typeface in turn: by name (`\IfFontExistsTF`), or from the files DeckCraft
    // draws the family with where TeX may not look (an Office app's own fonts); `last` runs when
    // none is there. `set` takes fontspec's font argument: `{Name}` or `{File.ttf}[Path=…]`.
    let chain = |family: &str, set: &dyn Fn(&str) -> String, last: &str| {
        let mut steps = Vec::new();
        // A name of the regular face alone ("CMU Serif Roman"): its family first, so that bold and
        // italic come with it.
        if let Some(stem) = [" Roman", " Regular"].iter().find_map(|w| family.strip_suffix(w)).filter(|s| !s.trim().is_empty()) {
            steps.push((format!("\\IfFontExistsTF{{{stem}}}"), format!("{{{stem}}}")));
        }
        steps.push((format!("\\IfFontExistsTF{{{family}}}"), format!("{{{family}}}")));
        steps.extend(family_files(family));
        steps.extend(
            deckcraft_fonts::substitutes(family)
                .iter()
                .filter(|s| !s.eq_ignore_ascii_case(family))
                .map(|s| (format!("\\IfFontExistsTF{{{s}}}"), format!("{{{s}}}"))),
        );
        // One step a line: `\IfFontExistsTF{A}{…}{%` ⏎ `\IfFontExistsTF{B}{…}{%` ⏎ `last}}`.
        let mut out = String::new();
        for (test, font) in &steps {
            let _ = writeln!(out, "{test}{{{}}}{{%", set(font));
        }
        out.push_str(last);
        out.push_str(&"}".repeat(steps.len()));
        out
    };
    let mut tex = String::new();
    tex.push_str("% The deck's typefaces (LuaLaTeX or XeLaTeX; pdfLaTeX keeps Latin Modern). A typeface that is\n");
    tex.push_str("% not installed gives way to the next one named, then to Latin Modern.\n");
    tex.push_str("\\usepackage{iftex}\n\\iftutex\n\\usepackage{fontspec}\n");
    if !is_latin_modern(body) {
        let _ = writeln!(tex, "{}", chain(body, &|n| format!("\\setmainfont{n}\\setsansfont{n}"), ""));
    }
    for (i, f) in others.iter().enumerate() {
        let m = format!("\\dcfont{}", letters(i));
        let _ = writeln!(tex, "{}", chain(f, &|n| format!("\\newfontfamily{m}{n}"), &format!("\\newcommand{m}{{}}")));
    }
    if !others.is_empty() {
        tex.push_str("\\else\n");
        for i in 0..others.len() {
            let _ = writeln!(tex, "\\newcommand\\dcfont{}{{}}", letters(i));
        }
    }
    tex.push_str("\\fi\n");
    tex
}

/// A step for [`preamble`] that loads `family` from the files DeckCraft draws it with: the
/// test (`\IfFileExists` on its regular face) and fontspec's font argument, with the bold, italic
/// and bold italic faces kept in the same folder. `None` when the family has no file DeckCraft
/// knows, or its path has characters TeX reads as commands.
fn family_files(family: &str) -> Option<(String, String)> {
    let files = deckcraft_fonts::FontDb::global().face_files(family);
    let pick = |italic: bool, weight: f64, bold: bool| {
        files
            .iter()
            .filter(|f| f.italic == italic && (f64::from(f.weight) >= 600.0) == bold)
            .min_by(|a, b| (f64::from(a.weight) - weight).abs().total_cmp(&(f64::from(b.weight) - weight).abs()))
    };
    let regular = pick(false, 400.0, false)?;
    let dir = regular.path.parent()?;
    let plain = |p: &std::path::Path| p.to_str().filter(|t| !t.chars().any(|c| "#%&{}\\^$~_".contains(c))).map(str::to_owned);
    let (dir_text, file) = (plain(dir)?, plain(std::path::Path::new(regular.path.file_name()?))?);
    let mut options = vec![format!("Path={{{dir_text}/}}")];
    if regular.index > 0 {
        options.push(format!("FontIndex={}", regular.index));
    }
    let mut bold = false;
    for (key, face) in [("BoldFont", pick(false, 700.0, true)), ("ItalicFont", pick(true, 400.0, false)), ("BoldItalicFont", pick(true, 700.0, true))]
    {
        // (A face in another folder or inside a collection stays out: fontspec takes one path.)
        if let Some(f) = face.filter(|f| f.index == 0 && f.path.parent() == Some(dir))
            && let Some(name) = f.path.file_name().and_then(|n| plain(std::path::Path::new(n)))
        {
            bold |= key == "BoldFont";
            options.push(format!("{key}={{{name}}}"));
        }
    }
    // Without a bold face DeckCraft draws bold with a heavier stroke; so does fontspec.
    if !bold {
        options.push("AutoFakeBold=2".to_owned());
    }
    Some((format!("\\IfFileExists{{{}}}", plain(&regular.path)?), format!("{{{file}}}[{}]", options.join(","))))
}
