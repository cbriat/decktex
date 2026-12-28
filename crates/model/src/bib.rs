//! Bibliographies: BibTeX entries read from `.bib` text, and how citations and reference lists
//! show them. Citations read as author and year ("Aoki et al., 2019", with a, b… when two entries
//! would read alike), as `natbib` with the `apalike` style sets them, or as numbers in the order
//! they are first cited. Reading is bounded: a file past the limits is read as far as they allow.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

/// One BibTeX entry: its type (`article`), its key and its fields as written (LaTeX).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BibEntry {
    pub kind: String,
    pub key: String,
    /// Lower-case field names and their values, `@string` abbreviations expanded.
    pub fields: Vec<(String, String)>,
}

impl BibEntry {
    /// The value of `field` (lower case), as written.
    pub fn field(&self, field: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k == field).map(|(_, v)| v.as_str())
    }

    /// The entry as BibTeX text.
    pub fn to_bibtex(&self) -> String {
        let mut out = format!("@{}{{{},\n", self.kind, self.key);
        for (k, v) in &self.fields {
            out.push_str(&format!("  {k} = {{{v}}},\n"));
        }
        out.push_str("}\n");
        out
    }
}

/// How citations read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CiteStyle {
    /// "[Aoki et al., 2019]", in the sentence "Aoki et al. [2019]".
    #[default]
    AuthorYear,
    /// "[3]", in the sentence "Aoki et al. [3]".
    Numeric,
}

impl CiteStyle {
    pub fn is_default(&self) -> bool {
        *self == CiteStyle::AuthorYear
    }
}

/// Bytes of `.bib` text read; entries kept.
const MAX_BYTES: usize = 32 << 20;
const MAX_ENTRIES: usize = 200_000;
/// Brace depth followed inside one value.
const MAX_DEPTH: usize = 64;

const MONTHS: [(&str, &str); 12] = [
    ("jan", "January"),
    ("feb", "February"),
    ("mar", "March"),
    ("apr", "April"),
    ("may", "May"),
    ("jun", "June"),
    ("jul", "July"),
    ("aug", "August"),
    ("sep", "September"),
    ("oct", "October"),
    ("nov", "November"),
    ("dec", "December"),
];

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    fn skip_space(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }
    fn ident(&mut self) -> String {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || b"_-:./+'!?*&".contains(&c)) {
            self.i += 1;
        }
        String::from_utf8_lossy(&self.s[start..self.i]).into_owned()
    }
    /// The text up to the brace or quote that closes the one at `self.i - 1`, braces balanced.
    fn delimited(&mut self, close: u8) -> Option<String> {
        let start = self.i;
        let mut depth = 0usize;
        while let Some(c) = self.peek() {
            match c {
                b'{' => {
                    depth += 1;
                    if depth > MAX_DEPTH {
                        return None;
                    }
                }
                b'}' if depth == 0 && close == b'}' => {
                    let text = String::from_utf8_lossy(&self.s[start..self.i]).into_owned();
                    self.i += 1;
                    return Some(text);
                }
                b'}' => depth = depth.saturating_sub(1),
                b'"' if depth == 0 && close == b'"' => {
                    let text = String::from_utf8_lossy(&self.s[start..self.i]).into_owned();
                    self.i += 1;
                    return Some(text);
                }
                b'\\' => self.i += 1,
                _ => {}
            }
            self.i += 1;
        }
        None
    }
    /// A field value: pieces joined by `#`, each braced, quoted, a number or an abbreviation.
    fn value(&mut self, strings: &HashMap<String, String>) -> Option<String> {
        let mut out = String::new();
        loop {
            self.skip_space();
            match self.peek()? {
                b'{' => {
                    self.i += 1;
                    out.push_str(&self.delimited(b'}')?);
                }
                b'"' => {
                    self.i += 1;
                    out.push_str(&self.delimited(b'"')?);
                }
                c if c.is_ascii_digit() => {
                    let start = self.i;
                    while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                        self.i += 1;
                    }
                    out.push_str(&String::from_utf8_lossy(&self.s[start..self.i]));
                }
                _ => {
                    let name = self.ident().to_ascii_lowercase();
                    if name.is_empty() {
                        return None;
                    }
                    match strings.get(&name) {
                        Some(v) => out.push_str(v),
                        None => out.push_str(MONTHS.iter().find(|(m, _)| *m == name).map_or(name.as_str(), |(_, full)| full)),
                    }
                }
            }
            self.skip_space();
            if self.peek() == Some(b'#') {
                self.i += 1;
            } else {
                return Some(out);
            }
        }
    }
}

/// The entries of BibTeX text `text` (`@string` abbreviations expanded; `@comment` and
/// `@preamble` skipped). An entry that cannot be read is left out.
pub fn parse(text: &str) -> Vec<BibEntry> {
    let bytes = &text.as_bytes()[..text.len().min(MAX_BYTES)];
    let mut r = Reader { s: bytes, i: 0 };
    let mut strings: HashMap<String, String> = HashMap::new();
    let mut out = Vec::new();
    while out.len() < MAX_ENTRIES {
        // The next entry starts at an `@`.
        match r.s.get(r.i..).and_then(|rest| rest.iter().position(|&c| c == b'@')) {
            Some(at) => r.i += at + 1,
            None => break,
        }
        let kind = r.ident().to_ascii_lowercase();
        r.skip_space();
        let close = match r.peek() {
            Some(b'{') => b'}',
            Some(b'(') => b')',
            _ => continue,
        };
        r.i += 1;
        match kind.as_str() {
            "comment" | "preamble" => {
                let _ = r.delimited(b'}');
                continue;
            }
            "string" => {
                r.skip_space();
                let name = r.ident().to_ascii_lowercase();
                r.skip_space();
                if r.peek() == Some(b'=') {
                    r.i += 1;
                    if let Some(v) = r.value(&strings) {
                        strings.insert(name, v);
                    }
                }
                continue;
            }
            _ => {}
        }
        r.skip_space();
        let key = r.ident();
        let mut entry = BibEntry { kind, key, fields: Vec::new() };
        loop {
            r.skip_space();
            match r.peek() {
                Some(b',') => r.i += 1,
                Some(c) if c == close => {
                    r.i += 1;
                    break;
                }
                None => break,
                _ => {}
            }
            r.skip_space();
            if r.peek() == Some(close) {
                r.i += 1;
                break;
            }
            let name = r.ident().to_ascii_lowercase();
            r.skip_space();
            if name.is_empty() || r.peek() != Some(b'=') {
                break;
            }
            r.i += 1;
            match r.value(&strings) {
                Some(v) => entry.fields.push((name, v.split_whitespace().collect::<Vec<_>>().join(" "))),
                None => break,
            }
        }
        if !entry.key.is_empty() {
            out.push(entry);
        }
    }
    out
}

/// LaTeX text as plain text: accents and special letters as Unicode, braces, math dollars and
/// formatting commands dropped, dashes and ties as typographers write them.
pub fn plain(latex: &str) -> String {
    const ACCENTS: &[(char, &str, &str)] = &[
        ('\'', "aeiouyAEIOUYcnsz", "áéíóúýÁÉÍÓÚÝćńśź"),
        ('`', "aeiouAEIOU", "àèìòùÀÈÌÒÙ"),
        ('^', "aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
        ('"', "aeiouyAEIOU", "äëïöüÿÄËÏÖÜ"),
        ('~', "anoANO", "ãñõÃÑÕ"),
        ('c', "csCS", "çşÇŞ"),
        ('v', "cszrnCSZRNe", "čšžřňČŠŽŘŇě"),
        ('u', "agAG", "ăğĂĞ"),
        ('H', "ouOU", "őűŐŰ"),
        ('=', "aeiouAEIOU", "āēīōūĀĒĪŌŪ"),
        ('.', "zZ", "żŻ"),
    ];
    const LETTERS: &[(&str, &str)] = &[
        ("ss", "ß"),
        ("o", "ø"),
        ("O", "Ø"),
        ("aa", "å"),
        ("AA", "Å"),
        ("ae", "æ"),
        ("AE", "Æ"),
        ("oe", "œ"),
        ("OE", "Œ"),
        ("l", "ł"),
        ("L", "Ł"),
        ("i", "ı"),
    ];
    let chars: Vec<char> = latex.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '{' | '}' | '$' => i += 1,
            '~' => {
                out.push(' ');
                i += 1;
            }
            '-' if chars.get(i + 1) == Some(&'-') => {
                let triple = chars.get(i + 2) == Some(&'-');
                out.push(if triple { '—' } else { '–' });
                i += if triple { 3 } else { 2 };
            }
            '\\' => {
                let next = chars.get(i + 1).copied();
                match next {
                    // An accent: `\'e`, `\'{e}`, `\c c`.
                    Some(a)
                        if ACCENTS.iter().any(|(k, ..)| *k == a)
                            && (!a.is_ascii_alphabetic() || chars.get(i + 2).is_some_and(|c| *c == '{' || *c == ' ')) =>
                    {
                        let mut j = i + 2;
                        while chars.get(j).is_some_and(|c| *c == '{' || *c == ' ') {
                            j += 1;
                        }
                        let base = chars.get(j).copied().unwrap_or(' ');
                        let (_, from, to) = ACCENTS.iter().find(|(k, ..)| *k == a).copied().unwrap_or((a, "", ""));
                        match from.chars().position(|f| f == base).and_then(|p| to.chars().nth(p)) {
                            Some(accented) => out.push(accented),
                            None => out.push(base),
                        }
                        i = j + 1;
                        while chars.get(i) == Some(&'}') {
                            i += 1;
                        }
                    }
                    Some(n) if n.is_ascii_alphabetic() => {
                        let mut j = i + 1;
                        while chars.get(j).is_some_and(char::is_ascii_alphabetic) {
                            j += 1;
                        }
                        let name: String = chars[i + 1..j].iter().collect();
                        if let Some((_, letter)) = LETTERS.iter().find(|(l, _)| *l == name) {
                            out.push_str(letter);
                        }
                        // Other commands (`\emph`, `\textit`, `\mathcal`…) go; their argument stays.
                        i = j;
                        while chars.get(i) == Some(&' ') && LETTERS.iter().any(|(l, _)| *l == name) {
                            i += 1;
                        }
                    }
                    Some(n) => {
                        // `\&`, `\%`, `\_`…: the character itself.
                        out.push(n);
                        i += 2;
                    }
                    None => i += 1,
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The words of `text` at brace depth 0 split on ` and `.
fn split_and(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    let words: Vec<&str> = text.split(' ').collect();
    for w in words {
        if depth == 0 && w.eq_ignore_ascii_case("and") {
            out.push(std::mem::take(&mut cur).trim().to_owned());
            continue;
        }
        depth += w.matches('{').count() as i32 - w.matches('}').count() as i32;
        cur.push_str(w);
        cur.push(' ');
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_owned());
    }
    out
}

/// A name's last name and initials: "Aoki, Stephanie K." and "Stephanie K. Aoki" both give
/// ("Aoki", "S. K.").
fn name_parts(name: &str) -> (String, String) {
    let (last, first) = match name.split_once(',') {
        Some((last, first)) => (last.trim().to_owned(), first.trim().to_owned()),
        None => {
            let words: Vec<&str> = name.split_whitespace().collect();
            // A braced group is one word: "{van der Pol}".
            match words.split_last() {
                Some((last, first)) => ((*last).to_owned(), first.join(" ")),
                None => (String::new(), String::new()),
            }
        }
    };
    let initials: Vec<String> = plain(&first)
        .split(|c: char| c.is_whitespace() || c == '.')
        .filter(|w| !w.is_empty())
        .map(|w| w.split('-').map(|p| p.chars().next().map(|c| format!("{c}.")).unwrap_or_default()).collect::<Vec<_>>().join("-"))
        .collect();
    (plain(&last), initials.join(" "))
}

/// The entry's authors (else editors) as (last name, initials).
fn people(e: &BibEntry) -> Vec<(String, String)> {
    let list = e.field("author").or_else(|| e.field("editor")).unwrap_or("");
    split_and(list).iter().filter(|n| !n.is_empty()).map(|n| name_parts(n)).collect()
}

/// The year an entry gives (or the start of its date).
pub fn year(e: &BibEntry) -> String {
    e.field("year").map(plain).or_else(|| e.field("date").map(|d| plain(d).chars().take(4).collect())).unwrap_or_else(|| "n.d.".into())
}

/// "Aoki", "Aoki and Khammash", "Aoki et al.": the authors as a citation names them.
pub fn short_authors(e: &BibEntry) -> String {
    let p = people(e);
    match p.as_slice() {
        [] => plain(e.field("title").unwrap_or(&e.key)).split_whitespace().take(3).collect::<Vec<_>>().join(" "),
        [a] => a.0.clone(),
        [a, b] => format!("{} and {}", a.0, b.0),
        [a, ..] => format!("{} et al.", a.0),
    }
}

/// What each cited key of a deck reads as.
#[derive(Clone, Debug, Default)]
pub struct CiteLabels {
    pub style: CiteStyle,
    /// key → (authors as a citation names them, year with its a/b letter, number).
    pub by_key: HashMap<String, (String, String, usize)>,
}

/// The labels of `keys` (in the order they are first cited), from `entries`.
pub fn labels(style: CiteStyle, entries: &[BibEntry], keys: &[String]) -> CiteLabels {
    let by_key: HashMap<&str, &BibEntry> = entries.iter().map(|e| (e.key.as_str(), e)).collect();
    let mut out = CiteLabels { style, by_key: HashMap::new() };
    // Entries that would read alike ("Briat et al., 2016") take a, b… in key order, as the
    // reference list sorts them.
    let mut alike: BTreeMap<(String, String), Vec<&str>> = BTreeMap::new();
    for k in keys {
        if let Some(e) = by_key.get(k.as_str()) {
            let group = alike.entry((short_authors(e), year(e))).or_default();
            if !group.contains(&k.as_str()) {
                group.push(k.as_str());
            }
        }
    }
    for ((authors, year), mut group) in alike {
        group.sort_by_key(|k| by_key.get(k).map(|e| plain(e.field("title").unwrap_or(""))).unwrap_or_default());
        let lettered = group.len() > 1;
        for (i, k) in group.iter().enumerate() {
            let letter = if lettered { char::from(b'a' + (i % 26) as u8).to_string() } else { String::new() };
            let number = keys.iter().position(|c| c == k).map_or(0, |p| p + 1);
            out.by_key.insert((*k).to_owned(), (authors.clone(), format!("{year}{letter}"), number));
        }
    }
    out
}

/// The keys a deck cites, in the order it first cites them (slides, then their shapes and
/// paragraphs, in order).
pub fn cited_keys(p: &crate::Presentation) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for slide in &p.slides {
        crate::walk(&slide.shapes, &mut |sh, _| {
            for para in sh.text.iter().flat_map(|t| t.paragraphs.iter()) {
                for run in &para.runs {
                    if let crate::text::RunKind::Cite { keys, .. } = &run.kind {
                        for k in keys {
                            if !out.contains(k) {
                                out.push(k.clone());
                            }
                        }
                    }
                }
            }
        });
    }
    out
}

/// The labels of every citation of `p`, from the entries it keeps.
pub fn deck_labels(p: &crate::Presentation) -> CiteLabels {
    let (style, entries) = p.latex.as_ref().map_or((CiteStyle::default(), &[][..]), |l| (l.cite_style, l.references.as_slice()));
    labels(style, entries, &cited_keys(p))
}

/// A citation of `keys` as the deck shows it: "[Aoki et al., 2019; Briat, 2016a]", or in the
/// sentence (`textual`) "Aoki et al. [2019]"; numbers "[1, 3]", "Aoki et al. [1]". An unknown key
/// reads "?", as LaTeX shows it.
pub fn cite_text(labels: &CiteLabels, keys: &[String], textual: bool) -> String {
    let parts: Vec<(Option<&String>, String)> = keys
        .iter()
        .map(|k| match labels.by_key.get(k) {
            Some((authors, year, n)) => match labels.style {
                CiteStyle::AuthorYear if textual => (Some(authors), year.clone()),
                CiteStyle::AuthorYear => (Some(authors), format!("{authors}, {year}")),
                CiteStyle::Numeric => (Some(authors), n.to_string()),
            },
            None => (None, "?".into()),
        })
        .collect();
    if textual {
        parts
            .iter()
            .map(|(authors, label)| match authors {
                Some(a) => format!("{a} [{label}]"),
                None => format!("[{label}]"),
            })
            .collect::<Vec<_>>()
            .join("; ")
    } else {
        let sep = if labels.style == CiteStyle::Numeric { ", " } else { "; " };
        format!("[{}]", parts.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join(sep))
    }
}

/// One entry of a reference list, as pieces of text and whether each is in italics:
/// "Aoki, S. K., Lillacci, G., and Khammash, M. (2019). A universal … controller. *Nature*,
/// 570(7762):533–537."
pub fn reference(e: &BibEntry) -> Vec<(String, bool)> {
    let p = people(e);
    let names: Vec<String> = p.iter().map(|(last, ini)| if ini.is_empty() { last.clone() } else { format!("{last}, {ini}") }).collect();
    let authors = match names.as_slice() {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    };
    let f = |name: &str| e.field(name).map(plain).filter(|v| !v.is_empty());
    let mut out: Vec<(String, bool)> = Vec::new();
    let lead = if authors.is_empty() { String::new() } else { format!("{authors} ") };
    out.push((format!("{lead}({}). ", year(e)), false));
    if let Some(t) = f("title") {
        let t = t.trim_end_matches('.').to_owned();
        out.push((format!("{t}. "), false));
    }
    let pages = f("pages").map(|p| p.replace('-', "–").replace("––", "–"));
    match e.kind.as_str() {
        "article" => {
            if let Some(j) = f("journal") {
                out.push((j, true));
                let mut tail = String::new();
                if let Some(v) = f("volume") {
                    tail.push_str(&format!(", {v}"));
                    if let Some(n) = f("number") {
                        tail.push_str(&format!("({n})"));
                    }
                }
                if let Some(p) = &pages {
                    tail.push_str(&if f("volume").is_some() { format!(":{p}") } else { format!(", {p}") });
                }
                out.push((format!("{tail}."), false));
            }
        }
        "inproceedings" | "conference" | "incollection" | "inbook" => {
            if let Some(b) = f("booktitle") {
                out.push(("In ".into(), false));
                out.push((b, true));
                let mut tail = String::new();
                if let Some(p) = &pages {
                    tail.push_str(&format!(", pages {p}"));
                }
                if let Some(pb) = f("publisher") {
                    tail.push_str(&format!(". {pb}"));
                }
                out.push((format!("{tail}."), false));
            }
        }
        "book" => {
            if let Some(pb) = f("publisher") {
                out.push((format!("{pb}."), false));
            }
        }
        "phdthesis" | "mastersthesis" => {
            let what = if e.kind == "phdthesis" { "PhD thesis" } else { "Master's thesis" };
            out.push((format!("{what}{}.", f("school").map(|s| format!(", {s}")).unwrap_or_default()), false));
        }
        _ => {
            if let Some(h) = f("howpublished").or_else(|| f("institution")).or_else(|| f("publisher")).or_else(|| f("journal")) {
                out.push((format!("{h}."), false));
            }
        }
    }
    out
}

/// The order a reference list sorts `entries` in: by authors, year and title (author-year
/// citations), or as first cited (`numbers`).
pub fn sort_for_list(entries: &mut [BibEntry], style: CiteStyle, keys_in_order: &[String]) {
    match style {
        CiteStyle::AuthorYear => entries.sort_by_cached_key(|e| {
            let names: Vec<String> = people(e).into_iter().map(|(l, i)| format!("{l} {i}")).collect();
            (names.join(" ").to_lowercase(), year(e), plain(e.field("title").unwrap_or("")).to_lowercase())
        }),
        CiteStyle::Numeric => entries.sort_by_key(|e| keys_in_order.iter().position(|k| *k == e.key).unwrap_or(usize::MAX)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BIB: &str = r#"
@string{nat = "Nature"}
@comment{ignored @article{nope, title={x}} }
@article{Aoki:19,
  author = {Aoki, Stephanie K. and Lillacci, Gabriele and Khammash, Mustafa},
  title = {A universal biomolecular integral feedback controller},
  journal = nat,
  volume = 570, number = {7762}, pages = {533--537}, year = 2019, month = jun
}
@inproceedings{Briat:16a, author = {Corentin Briat and Mustafa Khammash}, title = {A first}, booktitle = {CDC}, year = {2016}}
@article{Briat:16b, author = {Briat, C. and Khammash, M.}, title = {B second}, journal = {Automatica}, year = {2016}}
@book{Godel:31, author = {G{\"o}del, Kurt}, title = {On {T}heorems}, publisher = {Springer}, year = 1931}
"#;

    #[test]
    fn entries_read_with_their_abbreviations_and_accents() {
        let e = parse(BIB);
        let keys: Vec<&str> = e.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["Aoki:19", "Briat:16a", "Briat:16b", "Godel:31"]);
        assert!(keys.contains(&"Aoki:19") && keys.contains(&"Briat:16b"), "{keys:?}");
        assert!(!keys.contains(&"nope"), "a comment holds no entry");
        let aoki = &e[0];
        assert_eq!(aoki.field("journal"), Some("Nature"), "the abbreviation is expanded");
        assert_eq!(aoki.field("month"), Some("June"));
        let godel = e.iter().find(|e| e.kind == "book").unwrap();
        assert_eq!(plain(godel.field("author").unwrap()), "Gödel, Kurt");
    }

    #[test]
    fn citations_read_as_author_and_year_with_letters_for_twins() {
        let e = parse(BIB);
        let keys: Vec<String> = ["Briat:16b", "Aoki:19", "Briat:16a"].map(String::from).to_vec();
        let l = labels(CiteStyle::AuthorYear, &e, &keys);
        assert_eq!(cite_text(&l, &keys[1..2], false), "[Aoki et al., 2019]");
        assert_eq!(cite_text(&l, &keys[1..2], true), "Aoki et al. [2019]");
        let (a, b) = (cite_text(&l, &keys[2..3], false), cite_text(&l, &keys[0..1], false));
        assert!(a.contains("2016a") && b.contains("2016b"), "twins take letters in title order: {a} {b}");
        assert_eq!(cite_text(&l, &["missing".to_owned()], false), "[?]");
        let n = labels(CiteStyle::Numeric, &e, &keys);
        assert_eq!(cite_text(&n, &[keys[1].clone(), keys[0].clone()], false), "[2, 1]", "numbers follow the first citations");
    }

    #[test]
    fn a_reference_names_its_authors_year_title_and_venue() {
        let e = parse(BIB);
        let text: String = reference(&e[0]).iter().map(|(t, _)| t.as_str()).collect();
        assert!(text.starts_with("Aoki, S. K., Lillacci, G., and Khammash, M. (2019)."), "{text}");
        assert!(text.contains("Nature, 570(7762):533–537."), "{text}");
        assert!(reference(&e[0]).iter().any(|(t, italic)| *italic && t == "Nature"), "the journal in italics");
    }

    #[test]
    fn hostile_text_reads_without_panicking() {
        for bad in ["@", "@article{", "@article{k, title = {{{{", "@string{a = b # c #", "@article{k, a = \"x", &"{".repeat(10_000)] {
            let _ = parse(bad);
        }
    }
}
