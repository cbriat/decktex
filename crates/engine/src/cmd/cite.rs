//! Citations: the deck's BibTeX files, citations in text (`\cite`, `\citep`, `\citet`, natbib's),
//! their style, and a reference list. The deck keeps a copy of each cited entry, so it shows its
//! citations without its `.bib` files; the files are read again when a citation is made or searched.

use std::sync::Arc;

use deckcraft_model::bib::{self, BibEntry, CiteStyle};
use deckcraft_model::edit as ed;
use deckcraft_model::text::{Paragraph, Run, RunKind, RunProps, TextBody};
use deckcraft_model::{LatexDeck, Presentation};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, has_doc, str_param};
use crate::{Result, Session};

/// Tag on a slide the reference list fills.
pub(crate) const REFERENCES_TAG: (&str, &str) = ("DECKTEX_REFERENCES", "1");

/// Entries a reference slide lists.
const PER_SLIDE: usize = 8;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "cite.bibliography",
            "Bibliography…",
            ["Insert", "Citations"],
            None,
            "{add?: path, remove?: path, files?: [path], name?, data?: base64 (a .bib the window read)} → {files: [{path, entries}], missing: [path]} : the BibTeX files citations are looked up in (with no key, lists them)",
            has_doc,
            bibliography
        ),
        cmd!(
            "cite.search",
            "Find Citation",
            ["Insert", "Citations"],
            None,
            "{query: words (in the key, authors, title or year), limit?: n (20)} → [{key, label, title, year}] : entries of the deck's BibTeX files",
            has_doc,
            search
        ),
        cmd!(
            "cite.insert",
            "Insert Citation",
            ["Insert", "Citations"],
            None,
            "{keys?: [key] | key, textual?: bool (in the sentence, as \\citet; else bracketed, as \\citep)} → {missing: [key]} : a citation at the caret while text is edited; without keys, opens the Citation dialog",
            has_doc,
            insert
        ),
        cmd!(
            "cite.style",
            "Citation Style",
            ["Insert", "Citations"],
            None,
            "{style?: authorYear|numeric} → {style} : how citations read (\"[Aoki et al., 2019]\" or \"[1]\")",
            has_doc,
            style
        ),
        cmd!(
            "cite.references",
            "References Slide",
            ["Insert", "Citations"],
            None,
            "{} → {slides, entries} : the deck's reference list on slides at its end (made, or brought up to date)",
            has_doc,
            references
        ),
    ]
}

/// The entries of the `.bib` file at `path`, read once per session.
pub(crate) fn entries_of(s: &mut Session, path: &str) -> Option<Vec<BibEntry>> {
    if let Some(e) = s.bib_cache.get(path) {
        return Some(e.clone());
    }
    let bytes = crate::io::read_file(path).ok()?;
    let entries = bib::parse(&String::from_utf8_lossy(&bytes));
    s.bib_cache.insert(path.to_owned(), entries.clone());
    Some(entries)
}

/// Every entry of the deck's `.bib` files (first file first), then those the deck keeps.
fn all_entries(s: &mut Session) -> Result<Vec<BibEntry>> {
    let (files, kept) = {
        let doc = &s.doc()?.doc;
        doc.latex.as_ref().map_or((vec![], vec![]), |l| (l.bib_files.clone(), l.references.clone()))
    };
    let mut out = Vec::new();
    for f in files {
        out.extend(entries_of(s, &f).unwrap_or_default());
    }
    out.extend(kept);
    Ok(out)
}

fn bibliography(s: &mut Session, p: &Value) -> Result<Value> {
    let current = s.doc()?.doc.latex.as_ref().map(|l| l.bib_files.clone()).unwrap_or_default();
    let mut files = match p.get("files").and_then(Value::as_array) {
        Some(list) => list.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        None => current.clone(),
    };
    if let Some(add) = str_param(p, "add")
        && !files.iter().any(|f| f == add)
    {
        files.push(add.to_owned());
    }
    // A file the window read for us (`name`, `data`): its entries now, and its name (a path on
    // the desktop) to read it again later.
    if let (Some(name), Some(data)) = (str_param(p, "name"), str_param(p, "data")) {
        let bytes = super::base64_decode(data).ok_or_else(|| bad("cite.bibliography", "`data` is not base64"))?;
        let entries = bib::parse(&String::from_utf8_lossy(&bytes));
        if entries.is_empty() {
            return Err(bad("cite.bibliography", format!("{name} holds no BibTeX entry")));
        }
        s.bib_cache.insert(name.to_owned(), entries);
        if !files.iter().any(|f| f == name) {
            files.push(name.to_owned());
        }
    }
    if let Some(remove) = str_param(p, "remove") {
        files.retain(|f| f != remove);
    }
    let mut listed = Vec::new();
    let mut missing = Vec::new();
    for f in &files {
        // Read again (it may have changed), unless the window just handed it over.
        if str_param(p, "name") != Some(f.as_str()) {
            s.bib_cache.remove(f);
        }
        match entries_of(s, f) {
            Some(e) => listed.push(json!({"path": f, "entries": e.len()})),
            None => missing.push(json!(f)),
        }
    }
    if files != current {
        s.edit(move |doc, _| {
            doc.latex.get_or_insert_with(LatexDeck::default).bib_files = files;
            Ok(Value::Null)
        })?;
    }
    Ok(json!({"files": listed, "missing": missing}))
}

fn search(s: &mut Session, p: &Value) -> Result<Value> {
    let query = str_param(p, "query").unwrap_or("").to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let limit = p.get("limit").and_then(Value::as_u64).unwrap_or(20).max(1) as usize;
    let entries = all_entries(s)?;
    let mut seen = std::collections::HashSet::new();
    let found: Vec<Value> = entries
        .iter()
        .filter(|e| seen.insert(e.key.clone()))
        .filter(|e| {
            let hay = format!(
                "{} {} {} {}",
                e.key,
                bib::plain(e.field("author").or_else(|| e.field("editor")).unwrap_or("")),
                bib::plain(e.field("title").unwrap_or("")),
                e.field("year").unwrap_or("")
            )
            .to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .take(limit)
        .map(|e| {
            let label = bib::cite_text(
                &bib::labels(CiteStyle::AuthorYear, std::slice::from_ref(e), std::slice::from_ref(&e.key)),
                std::slice::from_ref(&e.key),
                false,
            );
            json!({"key": e.key, "label": label, "title": bib::plain(e.field("title").unwrap_or("")), "year": e.field("year").unwrap_or("")})
        })
        .collect();
    Ok(Value::Array(found))
}

/// Copies into the deck the entries of `keys` it does not keep yet (from its `.bib` files), and
/// answers the keys found nowhere.
pub(crate) fn keep_entries(s: &mut Session, keys: &[String]) -> Result<Vec<String>> {
    let kept: Vec<String> = s.doc()?.doc.latex.as_ref().map(|l| l.references.iter().map(|e| e.key.clone()).collect()).unwrap_or_default();
    let wanted: Vec<&String> = keys.iter().filter(|k| !kept.contains(k)).collect();
    if wanted.is_empty() {
        return Ok(vec![]);
    }
    let all = all_entries(s)?;
    let mut new = Vec::new();
    let mut missing = Vec::new();
    for k in wanted {
        match all.iter().find(|e| e.key == *k) {
            Some(e) => new.push(e.clone()),
            None => missing.push(k.clone()),
        }
    }
    if !new.is_empty() {
        // A step of its own, before the citation: a copy no citation uses is never listed.
        s.edit(move |doc, _| {
            doc.latex.get_or_insert_with(LatexDeck::default).references.extend(new);
            Ok(())
        })?;
    }
    Ok(missing)
}

/// The keys of `p`'s `keys` (a list, or one key, or comma-separated).
fn keys_param(p: &Value) -> Vec<String> {
    match p.get("keys") {
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(|k| k.trim().to_owned()).filter(|k| !k.is_empty()).collect(),
        Some(Value::String(one)) => one.split(',').map(|k| k.trim().to_owned()).filter(|k| !k.is_empty()).collect(),
        _ => vec![],
    }
}

/// A citation run of `keys` with the text's properties at the caret.
pub(crate) fn cite_run(keys: Vec<String>, textual: bool, props: RunProps) -> TextBody {
    let text = keys.join(",");
    let run = Run { text, props, kind: RunKind::Cite { keys, textual } };
    TextBody { paragraphs: vec![Paragraph { runs: vec![run], ..Default::default() }], ..Default::default() }
}

fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    let keys = keys_param(p);
    // Without keys: the Citation dialog, offering every entry of the deck's bibliography.
    if keys.is_empty() {
        let entries = search(s, &json!({"query": "", "limit": 500}))?;
        let all = if entries.as_array().is_some_and(|a| a.len() >= 500) { search(s, &json!({"query": "", "limit": usize::MAX}))? } else { entries };
        s.ui_requests.push(crate::UiRequest::Dialog { id: "cite".into(), params: json!({"entries": all}) });
        return Ok(json!({"dialog": true}));
    }
    if s.doc()?.selection.text.is_none() {
        return Err(bad("cite.insert", "place the caret in text first"));
    }
    let textual = p.get("textual").and_then(Value::as_bool).unwrap_or(false);
    let missing = keep_entries(s, &keys)?;
    super::text::edit_text(s, move |body, t| {
        let (a, b) = t.ordered();
        let at = ed::delete(body, a, b);
        let props = ed::props_at(body, at);
        let c = ed::insert_body(body, at, &cite_run(keys, textual, props));
        t.anchor = c;
        t.caret = c;
    })?;
    Ok(json!({"missing": missing}))
}

fn style(s: &mut Session, p: &Value) -> Result<Value> {
    let wanted = match str_param(p, "style") {
        None => None,
        Some("authorYear" | "author-year" | "authoryear") => Some(CiteStyle::AuthorYear),
        Some("numeric" | "numbers") => Some(CiteStyle::Numeric),
        Some(other) => return Err(bad("cite.style", format!("unknown style `{other}`: use authorYear or numeric"))),
    };
    if let Some(st) = wanted {
        s.edit(move |doc, _| {
            doc.latex.get_or_insert_with(LatexDeck::default).cite_style = st;
            Ok(Value::Null)
        })?;
    }
    let st = s.doc()?.doc.latex.as_ref().map(|l| l.cite_style).unwrap_or_default();
    Ok(json!({"style": if st == CiteStyle::Numeric { "numeric" } else { "authorYear" }}))
}

/// The paragraphs of a reference list: one an entry, its venue in italics; numbered when the
/// citations are.
pub(crate) fn reference_paragraphs(doc: &Presentation) -> Vec<Paragraph> {
    let keys = bib::cited_keys(doc);
    let (style, kept) = doc.latex.as_ref().map_or((CiteStyle::default(), vec![]), |l| (l.cite_style, l.references.clone()));
    let mut entries: Vec<BibEntry> = kept.into_iter().filter(|e| keys.contains(&e.key)).collect();
    bib::sort_for_list(&mut entries, style, &keys);
    let labels = bib::labels(style, &entries, &keys);
    entries
        .iter()
        .map(|e| {
            let mut runs = Vec::new();
            if style == CiteStyle::Numeric {
                let n = labels.by_key.get(&e.key).map_or(0, |l| l.2);
                runs.push(Run::new(format!("[{n}] ")));
            }
            for (text, italic) in bib::reference(e) {
                let mut r = Run::new(text);
                if italic {
                    r.props.italic = Some(true);
                }
                runs.push(r);
            }
            Paragraph { runs, ..Default::default() }
        })
        .collect()
}

fn references(s: &mut Session, _p: &Value) -> Result<Value> {
    let count = reference_paragraphs(&s.doc()?.doc).len();
    if count == 0 {
        return Err(bad("cite.references", "the deck cites nothing yet"));
    }
    let slides = s.edit(reference_slides)?;
    Ok(json!({"slides": slides, "entries": count}))
}

/// The reference list made again at the end of `doc`, on as many slides as it needs (the old ones
/// go): the number of slides.
pub(crate) fn reference_slides(doc: &mut Presentation, _sel: &mut crate::Selection) -> Result<usize> {
    let paras = reference_paragraphs(doc);
    let chunks: Vec<Vec<Paragraph>> = paras.chunks(PER_SLIDE).map(<[Paragraph]>::to_vec).collect();
    let slides = chunks.len();
    let (name, value) = REFERENCES_TAG;
    // The old reference slides go; the list is made again at the end of the deck.
    doc.slides.retain(|sl| !sl.tags.iter().any(|(k, v)| k == name && v == value));
    let layout = super::slide::find_layout(doc, &json!("titleAndContent"), 0)
        .or_else(|| super::slide::find_layout(doc, &json!("titleOnly"), 0))
        .ok_or_else(|| bad("cite.references", "no layout for a list"))?;
    for (i, chunk) in chunks.into_iter().enumerate() {
        let mut slide = deckcraft_model::defaults::new_slide(doc, layout).ok_or_else(|| bad("cite.references", super::NO_ID_SPACE))?;
        slide.tags.push((name.to_owned(), value.to_owned()));
        let title = if i == 0 { "References".to_owned() } else { format!("References ({})", i + 1) };
        let mut body_done = false;
        for sh in &mut slide.shapes {
            let kind = sh.ph_type();
            if kind.is_some_and(|k| k.is_title()) {
                sh.text = Some(TextBody::from_text(&title));
            } else if !body_done
                && matches!(kind, Some(deckcraft_model::PhType::Obj | deckcraft_model::PhType::Body))
                && sh.ph.as_ref().is_some_and(|p| p.idx == 1)
            {
                let mut body = TextBody { paragraphs: chunk.clone(), ..Default::default() };
                // A list without bullets, small, shrunk to fit.
                for para in &mut body.paragraphs {
                    para.props.bullet = Some(deckcraft_model::text::Bullet::None);
                    para.props.margin_left = Some(0.0);
                    para.props.indent = Some(0.0);
                    for r in &mut para.runs {
                        r.props.size = Some(12.0);
                    }
                }
                body.body.autofit = Some(deckcraft_model::text::AutoFit::Shrink { font_scale: Some(1.0), line_reduction: 0.0 });
                sh.text = Some(body);
                body_done = true;
            }
        }
        doc.slides.push(Arc::new(slide));
    }
    Ok(slides)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    const BIB: &str = "@article{Aoki:19, author={Aoki, S. and Lillacci, G. and Khammash, M.}, title={A universal controller}, journal={Nature}, year=2019}\n@article{Briat:16, author={Briat, C. and Khammash, M.}, title={Antithetic feedback}, journal={Cell Systems}, year=2016}";

    fn deck() -> Session {
        let mut s = Session::with_new();
        s.execute("cite.bibliography", &json!({"name": "refs.bib", "data": crate::cmd::base64_encode(BIB.as_bytes())})).unwrap();
        s.execute("insert.textBox", &json!({"rect": [40, 60, 600, 200]})).unwrap();
        s
    }

    fn shown(s: &Session) -> String {
        let doc = &s.doc().unwrap().doc;
        let labels = deckcraft_model::bib::deck_labels(doc);
        let mut out = String::new();
        deckcraft_model::walk(&doc.slides[0].shapes, &mut |sh, _| {
            for p in sh.text.iter().flat_map(|t| t.paragraphs.iter()) {
                for r in &p.runs {
                    match &r.kind {
                        deckcraft_model::text::RunKind::Cite { keys, textual } => {
                            out.push_str(&deckcraft_model::bib::cite_text(&labels, keys, *textual))
                        }
                        _ => out.push_str(&r.text),
                    }
                }
            }
        });
        out
    }

    #[test]
    fn typed_and_inserted_citations_read_from_the_bibliography_and_make_a_reference_list() {
        let mut s = deck();
        for c in "Adaptation \\citep{Aoki:19}".chars() {
            s.execute("text.insert", &json!({"text": c.to_string()})).unwrap();
        }
        s.execute("text.insert", &json!({"text": " as in "})).unwrap();
        let r = s.execute("cite.insert", &json!({"keys": ["Briat:16", "Nobody:00"], "textual": true})).unwrap();
        assert_eq!(r["missing"], json!(["Nobody:00"]), "an unknown key is reported");
        let text = shown(&s);
        assert!(text.contains("Adaptation [Aoki et al., 2019] as in Briat and Khammash [2016]"), "{text}");
        assert!(!text.contains("\\citep"), "the typed command became a citation");
        // The deck keeps the cited entries: it shows them without its .bib file.
        let kept: Vec<String> = s.doc().unwrap().doc.latex.as_ref().unwrap().references.iter().map(|e| e.key.clone()).collect();
        assert!(kept.contains(&"Aoki:19".to_owned()) && kept.contains(&"Briat:16".to_owned()));
        // Numbers, in the order first cited.
        s.execute("cite.style", &json!({"style": "numeric"})).unwrap();
        assert!(shown(&s).contains("Adaptation [1] as in Briat and Khammash [2]"), "{}", shown(&s));
        s.execute("edit.undo", &json!({})).unwrap();
        // The reference list: a slide at the end, made again rather than added twice.
        s.execute("text.exit", &json!({})).unwrap();
        let first = s.execute("cite.references", &json!({})).unwrap();
        assert_eq!(first["entries"], 2);
        let slides = s.doc().unwrap().doc.slides.len();
        s.execute("cite.references", &json!({})).unwrap();
        assert_eq!(s.doc().unwrap().doc.slides.len(), slides, "brought up to date, not duplicated");
        // LaTeX: natbib citations and a reference frame with the labels the slides show.
        let tex = crate::cmd::texexport::beamer(&s.doc().unwrap().doc, "deck").tex;
        assert!(tex.contains("\\citep{Aoki:19}") && tex.contains("\\citet{Briat:16,Nobody:00}"));
        assert!(tex.contains("\\usepackage[square]{natbib}") && tex.contains("\\bibitem[Aoki et~al.(2019)]{Aoki:19}"));
    }
}
