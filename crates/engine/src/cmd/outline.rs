//! Outline slides, as beamer's `\tableofcontents`: the deck's sections listed on a slide, either
//! once (after the current slide) or at the start of each section with that section highlighted
//! and the others greyed (`\AtBeginSection` with `\tableofcontents[currentsection]`). Made again
//! each time, so they follow the sections.

use std::sync::Arc;

use deckcraft_color::{ColorTransform, SchemeSlot};
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::text::{Bullet, Paragraph, Run, RunProps, Spacing, TextBody};
use deckcraft_model::{PhType, Presentation, Slide, SlideId};
use serde_json::{Value, json};

use super::{CommandSpec, bad, cmd, has_doc};
use crate::{Result, Session};

/// The tag on an outline slide: `all`, or `section:<n>` for the one opening section `n`.
pub(crate) const TAG: &str = "DECKTEX_OUTLINE";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "outline.insert",
        "Outline",
        ["Insert", "Slides"],
        None,
        "{eachSection?: bool} → {slides} : the deck's sections listed on a slide after the current one, or (eachSection) at the start of each section with it highlighted; outline slides made before are replaced",
        has_doc,
        insert
    )]
}

/// What an outline slide is: `None` (all sections), `Some(n)` (opening section `n`).
pub(crate) fn kind_of(slide: &Slide) -> Option<Option<usize>> {
    let (_, v) = slide.tags.iter().find(|(k, _)| k == TAG)?;
    Some(v.strip_prefix("section:").and_then(|n| n.parse().ok()))
}

/// Whether section `sec` is outlined (a `\section` in LaTeX): it has a name, and not the one
/// given to the slides before the first section made (the title slide's, as no beamer section).
pub(crate) fn outlined(sec: &deckcraft_model::Section) -> bool {
    let name = sec.name.trim();
    !name.is_empty() && name != "Default Section"
}

/// Whether `shape` is an outline slide's list (its content placeholder).
pub(crate) fn is_list(shape: &deckcraft_model::Shape) -> bool {
    matches!(shape.ph_type(), Some(PhType::Obj | PhType::Body)) && shape.ph.as_ref().is_some_and(|p| p.idx == 1)
}

/// The list of `names`, section `current` (when given) in bold in the theme's main colour and the
/// others greyed.
fn list(names: &[String], current: Option<usize>) -> Vec<Paragraph> {
    names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let mut props = RunProps { size: Some(24.0), ..Default::default() };
            match current {
                Some(c) if c == i => {
                    props.bold = Some(true);
                    props.fill = Some(Fill::solid(ColorRef::scheme(SchemeSlot::Accent1)));
                }
                Some(_) => props.fill = Some(Fill::solid(ColorRef::scheme(SchemeSlot::Tx1).with(ColorTransform::Alpha(40000)))),
                None => {}
            }
            let mut p = Paragraph { runs: vec![Run::with(name.clone(), props.clone())], end_props: props, ..Default::default() };
            p.props.bullet = Some(Bullet::AutoNum { scheme: "arabicPeriod".into(), start_at: 1 });
            p.props.space_before = Some(Spacing::Pts(12.0));
            p
        })
        .collect()
}

/// A new outline slide (`current`: the section it opens, if any).
pub(crate) fn outline_slide(doc: &mut Presentation, names: &[String], current: Option<usize>) -> Result<Slide> {
    let layout = super::slide::find_layout(doc, &json!("titleAndContent"), 0).ok_or_else(|| bad("outline.insert", "no layout for a list"))?;
    let mut slide = deckcraft_model::defaults::new_slide(doc, layout).ok_or_else(|| bad("outline.insert", super::NO_ID_SPACE))?;
    slide.tags.push((TAG.to_owned(), current.map_or_else(|| "all".to_owned(), |n| format!("section:{n}"))));
    let mut filled = false;
    for sh in &mut slide.shapes {
        let kind = sh.ph_type();
        if kind.is_some_and(PhType::is_title) {
            sh.text = Some(TextBody::from_text("Outline"));
        } else if !filled && is_list(sh) {
            sh.text = Some(TextBody { paragraphs: list(names, current), ..Default::default() });
            filled = true;
        }
    }
    Ok(slide)
}

fn insert(s: &mut Session, p: &Value) -> Result<Value> {
    let each = p.get("eachSection").and_then(Value::as_bool).unwrap_or(false);
    let made = s.edit(move |doc, sel| {
        // The old outline slides go first.
        let old: Vec<SlideId> = doc.slides.iter().filter(|sl| kind_of(sl).is_some()).map(|sl| sl.id).collect();
        let current_id = doc.slides.get(sel.slide).filter(|sl| kind_of(sl).is_none()).map(|sl| sl.id);
        doc.slides.retain(|sl| !old.contains(&sl.id));
        for sec in &mut doc.sections {
            sec.slides.retain(|id| !old.contains(id));
        }
        let names: Vec<String> = doc.sections.iter().filter(|sec| outlined(sec)).map(|sec| sec.name.trim().to_owned()).collect();
        if names.is_empty() {
            return Err(bad("outline.insert", "the deck has no sections yet: add some (Home ▸ Section) to outline it"));
        }
        let mut made = 0;
        if each {
            // Before each named section's first slide, as part of that section.
            let mut n = 0;
            for si in 0..doc.sections.len() {
                if !outlined(&doc.sections[si]) {
                    continue;
                }
                let first = doc.sections[si].slides.first().copied();
                let slide = outline_slide(doc, &names, Some(n))?;
                let id = slide.id;
                let at = first.and_then(|f| doc.slides.iter().position(|sl| sl.id == f)).unwrap_or(doc.slides.len());
                doc.slides.insert(at, Arc::new(slide));
                doc.sections[si].slides.insert(0, id);
                made += 1;
                n += 1;
            }
        } else {
            // After the current slide, in its section.
            let slide = outline_slide(doc, &names, None)?;
            let id = slide.id;
            let at = current_id.and_then(|c| doc.slides.iter().position(|sl| sl.id == c)).map_or(doc.slides.len(), |i| i + 1);
            doc.slides.insert(at, Arc::new(slide));
            if let Some(c) = current_id
                && let Some(sec) = doc.sections.iter_mut().find(|sec| sec.slides.contains(&c))
                && let Some(pos) = sec.slides.iter().position(|x| *x == c)
            {
                sec.slides.insert(pos + 1, id);
            }
            made = 1;
            sel.slide = at;
        }
        sel.slide = sel.slide.min(doc.slides.len().saturating_sub(1));
        Ok(made)
    })?;
    Ok(json!({"slides": made}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline_slides(s: &Session) -> Vec<(usize, Option<usize>, Vec<String>, Option<usize>)> {
        // (slide index, section it opens, names listed, the bold one)
        let doc = &s.doc().unwrap().doc;
        doc.slides
            .iter()
            .enumerate()
            .filter_map(|(i, sl)| {
                let kind = kind_of(sl)?;
                let list = sl.shapes.iter().find(|sh| is_list(sh))?.text.as_ref()?;
                let names = list.paragraphs.iter().map(Paragraph::text).collect();
                let bold = list.paragraphs.iter().position(|p| p.runs.iter().any(|r| r.props.bold == Some(true)));
                Some((i, kind, names, bold))
            })
            .collect()
    }

    #[test]
    fn outlines_follow_the_sections_and_export_as_a_table_of_contents() {
        let mut s = Session::with_new();
        assert!(s.execute("outline.insert", &json!({})).is_err(), "no sections, nothing to outline");
        for _ in 0..3 {
            s.execute("slide.new", &json!({})).unwrap();
        }
        for (at, name) in [(1, "Intro"), (2, "Results"), (3, "Outlook")] {
            s.execute("section.add", &json!({"at": at, "name": name})).unwrap();
        }
        let n = s.doc().unwrap().doc.slides.len();
        // One outline after the title slide, listing the named sections (not the title slide's).
        s.execute("slide.go", &json!({"index": 0})).unwrap();
        s.execute("outline.insert", &json!({})).unwrap();
        let one = outline_slides(&s);
        assert_eq!(one.len(), 1);
        assert_eq!((one[0].0, one[0].1, one[0].3), (1, None, None), "after the current slide, nothing highlighted");
        assert_eq!(one[0].2, ["Intro", "Results", "Outlook"]);
        // At each section: the single one replaced, one opening each section with it highlighted.
        s.execute("section.rename", &json!({"index": 2, "name": "Findings"})).unwrap();
        s.execute("outline.insert", &json!({"eachSection": true})).unwrap();
        let each = outline_slides(&s);
        assert_eq!(s.doc().unwrap().doc.slides.len(), n + 3);
        for (k, (i, kind, names, bold)) in each.iter().enumerate() {
            assert_eq!((*kind, *bold), (Some(k), Some(k)), "slide {i} opens section {k} and shows it");
            assert_eq!(names[1], "Findings", "made again from the sections");
            let doc = &s.doc().unwrap().doc;
            let sec = doc.sections.iter().find(|sec| sec.name == names[k]).unwrap();
            assert_eq!(sec.slides.first(), Some(&doc.slides[*i].id), "first in its section");
        }
        s.execute("outline.insert", &json!({"eachSection": true})).unwrap();
        assert_eq!(s.doc().unwrap().doc.slides.len(), n + 3, "run again, replaced not added");
        // LaTeX: a \section before each section's first frame, which is its table of contents.
        let doc = s.doc().unwrap().doc.clone();
        let tex = crate::cmd::texexport::beamer(&doc, "deck").tex;
        assert_eq!(tex.matches("\\section{").count(), 3, "{tex}");
        assert!(!tex.contains("\\section{Default Section}"));
        for name in ["Intro", "Findings", "Outlook"] {
            let at = tex.find(&format!("\\section{{{name}}}")).unwrap();
            let next = &tex[at..];
            let frame_end = next.find("\\end{frame}").unwrap();
            assert!(next[..frame_end].contains("\\tableofcontents[sectionstyle=show/shaded"), "{name} opens with its outline");
        }
        // Each run undone in one step: back to the single outline.
        s.execute("edit.undo", &json!({})).unwrap();
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(outline_slides(&s).len(), 1);
    }
}
