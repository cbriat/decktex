//! Footnotes (`deckcraft_model::footnote`): typed as LaTeX's `\footnote{text}`, or inserted and
//! edited here; the slide shows them at its foot, numbered in reading order.

use deckcraft_model::edit as ed;
use deckcraft_model::text::{Paragraph, Run, RunKind, TextBody};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, has_slide, str_param};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "footnote.insert",
            "Footnote",
            ["Insert", "Citations"],
            None,
            "{text?} : a footnote at the caret while text is edited (its number in the line, its text at the slide's foot); without text, opens the Footnote dialog",
            has_slide,
            insert
        ),
        cmd!(
            "footnote.edit",
            "Edit Footnote",
            ["Insert", "Citations"],
            None,
            "{text?} → {text} : the footnote just before the caret gets `text` (empty removes it); without text, opens the Footnote dialog on it",
            has_slide,
            edit
        ),
    ]
}

fn marker(text: String, props: deckcraft_model::text::RunProps) -> TextBody {
    let run = Run { text: String::new(), props, kind: RunKind::Footnote { text } };
    TextBody { paragraphs: vec![Paragraph { runs: vec![run], ..Default::default() }], ..Default::default() }
}

fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    if s.doc()?.selection.text.is_none() {
        return Err(bad("footnote.insert", "place the caret in text first"));
    }
    let Some(text) = str_param(p, "text").map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned) else {
        // The dialog: on the footnote just before the caret, else for a new one.
        let params = match before_caret(s)? {
            Some((.., old)) => json!({"text": old, "edit": true}),
            None => json!({"text": ""}),
        };
        s.ui_requests.push(crate::UiRequest::Dialog { id: "footnote".into(), params });
        return Ok(json!({"dialog": true}));
    };
    super::text::edit_text(s, move |body, t| {
        let (a, b) = t.ordered();
        let at = ed::delete(body, a, b);
        let props = ed::props_at(body, at);
        let c = ed::insert_body(body, at, &marker(text, props));
        t.anchor = c;
        t.caret = c;
    })?;
    Ok(json!({}))
}

/// The footnote run just before the caret: (paragraph, run index, its text).
fn before_caret(s: &Session) -> Result<Option<(usize, usize, String)>> {
    let doc = s.doc()?;
    let Some(t) = doc.selection.text.clone() else { return Ok(None) };
    let Some(body) = super::text::body_of(doc, &t) else { return Ok(None) };
    let Some(para) = body.paragraphs.get(t.caret.0) else { return Ok(None) };
    let mut at = 0;
    for (ri, r) in para.runs.iter().enumerate() {
        at += r.char_len();
        if at == t.caret.1 {
            if let RunKind::Footnote { text } = &r.kind {
                return Ok(Some((t.caret.0, ri, text.clone())));
            }
            return Ok(None);
        }
        if at > t.caret.1 {
            return Ok(None);
        }
    }
    Ok(None)
}

fn edit(s: &mut Session, p: &Value) -> Result<Value> {
    let (para, ri, old) = before_caret(s)?.ok_or_else(|| bad("footnote.edit", "put the caret just after a footnote's number"))?;
    let Some(text) = str_param(p, "text").map(str::trim).map(str::to_owned) else {
        s.ui_requests.push(crate::UiRequest::Dialog { id: "footnote".into(), params: json!({"text": old, "edit": true}) });
        return Ok(json!({"dialog": true, "text": old}));
    };
    let shown = text.clone();
    super::text::edit_text(s, move |body, t| {
        let Some(p) = body.paragraphs.get_mut(para) else { return };
        if text.is_empty() {
            // Empty: the footnote goes, and the caret stays where its number was.
            let start: usize = p.runs.iter().take(ri).map(Run::char_len).sum();
            let at = ed::delete(body, (para, start), (para, start + 1));
            t.anchor = at;
            t.caret = at;
        } else if let Some(Run { kind: RunKind::Footnote { text: old }, .. }) = p.runs.get_mut(ri) {
            *old = text;
        }
    })?;
    Ok(json!({"text": shown}))
}

/// When the `}` just typed at `ch` closes `\footnote{…}` in paragraph `p`'s plain text (braces
/// inside balanced): its range and its text.
pub(crate) fn span(p: &Paragraph, ch: usize) -> Option<(usize, usize, String)> {
    const HEAD: &str = "\\footnote{";
    let chars: Vec<char> = p.text().chars().take(ch).collect();
    if chars.len() != ch || chars.last() != Some(&'}') {
        return None;
    }
    let text: String = chars.iter().collect();
    // The latest `\footnote{` whose braces the typed `}` closes.
    let mut from = text.len();
    while let Some(byte) = text[..from].rfind(HEAD) {
        let inner_start = byte + HEAD.len();
        let inner = &text[inner_start..text.len() - 1];
        let mut depth = 0i32;
        let balanced = inner.chars().all(|c| {
            depth += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            depth >= 0
        }) && depth == 0;
        if balanced && !inner.contains(['\u{FFFC}', '\u{b}']) && !inner.trim().is_empty() {
            let start = text[..byte].chars().count();
            return Some((start, ch, inner.trim().to_owned()));
        }
        from = byte;
    }
    None
}

/// After a `}` is typed: turn the `\footnote{…}` it closes into a footnote. `true` when it did.
pub(crate) fn typed(s: &mut Session) -> Result<bool> {
    let Some(t) = s.doc()?.selection.text.clone() else { return Ok(false) };
    if t.anchor != t.caret {
        return Ok(false);
    }
    let found = {
        let st = s.doc()?;
        super::text::body_of(st, &t).and_then(|b| b.paragraphs.get(t.caret.0)).and_then(|p| span(p, t.caret.1))
    };
    let Some((start, end, text)) = found else { return Ok(false) };
    let para = t.caret.0;
    super::text::edit_text(s, move |body, t| {
        let at = ed::delete(body, (para, start), (para, end));
        let props = ed::props_at(body, at);
        let c = ed::insert_body(body, at, &marker(text, props));
        t.anchor = c;
        t.caret = c;
    })?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::Session;

    fn texts(s: &Session) -> Vec<String> {
        deckcraft_model::footnote::of_slide(&s.doc().unwrap().doc.slides[0]).into_iter().map(|n| n.3).collect()
    }

    #[test]
    fn footnotes_are_typed_numbered_in_reading_order_edited_and_exported() {
        let mut s = Session::with_new();
        s.execute("insert.textBox", &json!({"rect": [40, 200, 400, 80]})).unwrap();
        for c in "Second box\\footnote{Its {braced} note}".chars() {
            s.execute("text.insert", &json!({"text": c.to_string()})).unwrap();
        }
        s.execute("text.exit", &json!({})).unwrap();
        // A box later in reading order: shapes are read in their order on the slide.
        s.execute("insert.textBox", &json!({"rect": [40, 60, 400, 80]})).unwrap();
        s.execute("text.insert", &json!({"text": "Third"})).unwrap();
        s.execute("footnote.insert", &json!({"text": "50% of it"})).unwrap();
        assert_eq!(texts(&s), ["Its {braced} note", "50% of it"], "numbered by the shapes' order");
        // The number shows in the slide's foot.
        let doc = s.doc().unwrap().doc.clone();
        let ctx = deckcraft_model::resolve::Ctx::for_slide(&doc, &doc.slides[0]).unwrap();
        let foot = deckcraft_model::footnote::foot(&ctx, &doc.slides[0]);
        let shown = foot.iter().filter_map(|f| f.text.as_ref()).map(|t| t.text()).collect::<String>();
        assert!(shown.contains("1 Its braced note") && shown.contains("2 50% of it"), "{shown}");
        // LaTeX: marks in the text, texts at the frame's foot; a bare % is escaped.
        let tex = crate::cmd::texexport::beamer(&doc, "deck").tex;
        assert!(tex.contains("Second box\\footnotemark[1]") && tex.contains("\\footnotetext[2]{50\\% of it}"), "{tex}");
        // Edited, then removed with an empty text.
        s.execute("footnote.edit", &json!({"text": "Half of it"})).unwrap();
        assert_eq!(texts(&s)[1], "Half of it");
        s.execute("footnote.edit", &json!({"text": ""})).unwrap();
        assert_eq!(texts(&s).len(), 1);
    }
}
