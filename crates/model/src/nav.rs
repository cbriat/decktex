//! Navigation drawn from the deck's structure, as beamer talks show it: a shape on a master or
//! layout tagged [`TAG`] lists the deck's sections with the slide's own highlighted, or grows
//! along its width as the talk goes on. The shape itself is a template; every slide shows it
//! filled in for that slide ([`on_slide`]), so it follows sections and slides as they change.
//!
//! Deck fields ([`field`]) give text boxes the slide count, the deck's title and author and the
//! slide's section, for footers.

use crate::text::{Paragraph, Run, RunKind, TextBody};
use crate::{Presentation, Section, Shape, Slide};

/// The tag key of a navigation shape. Its value is a [`Nav`] name.
pub const TAG: &str = "DECKTEX_NAV";

/// What a navigation shape shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    /// The sections in one line (a bar along the top or bottom).
    Row,
    /// The sections one under the other (a side bar).
    Column,
    /// A bar whose width is the share of the talk shown so far.
    Progress,
}

impl Nav {
    pub fn name(self) -> &'static str {
        match self {
            Nav::Row => "sections",
            Nav::Column => "sectionList",
            Nav::Progress => "progress",
        }
    }

    pub fn parse(name: &str) -> Option<Nav> {
        [Nav::Row, Nav::Column, Nav::Progress].into_iter().find(|n| n.name() == name)
    }
}

/// What `shape` shows as navigation, if it is a navigation shape.
pub fn kind(shape: &Shape) -> Option<Nav> {
    shape.tags.iter().find(|(k, _)| k == TAG).and_then(|(_, v)| Nav::parse(v))
}

/// Whether section `sec` is one a talk lists (a `\section` in LaTeX): it has a name, and not the
/// one given to the slides before the first section made (the title slide's).
pub fn listed(sec: &Section) -> bool {
    let name = sec.name.trim();
    !name.is_empty() && name != "Default Section"
}

/// The listed section `slide` belongs to: (its index in `pres.sections`).
fn current_section(pres: &Presentation, slide: &Slide) -> Option<usize> {
    pres.section_of(slide.id).filter(|&i| pres.sections.get(i).is_some_and(listed))
}

/// Navigation shape `shape` as `slide` shows it; `None` when `shape` is no navigation shape (it
/// shows as it is). A section list keeps the template's first paragraph's look for the slide's
/// section and its second's (else the first's) for the others.
pub fn on_slide(pres: &Presentation, slide: &Slide, shape: &Shape) -> Option<Shape> {
    let nav = kind(shape)?;
    let mut out = shape.clone();
    match nav {
        Nav::Progress => {
            let n = pres.slides.len().max(1);
            let at = pres.slides.iter().position(|s| s.id == slide.id).map_or(0, |i| i + 1);
            if let Some(x) = out.xfrm.as_mut() {
                x.w *= at as f64 / n as f64;
            }
        }
        Nav::Row | Nav::Column => {
            let template = shape.text.clone().unwrap_or_default();
            let here = template.paragraphs.first().cloned().unwrap_or_default();
            let other = template.paragraphs.get(1).cloned().unwrap_or_else(|| here.clone());
            let look = |p: &Paragraph| p.runs.first().map(|r| r.props.clone()).unwrap_or_else(|| p.end_props.clone());
            let current = current_section(pres, slide);
            let names: Vec<(bool, &str)> =
                pres.sections.iter().enumerate().filter(|(_, s)| listed(s)).map(|(i, s)| (Some(i) == current, s.name.trim())).collect();
            let mut body = TextBody { paragraphs: Vec::new(), ..template };
            if nav == Nav::Row {
                let mut p = Paragraph { runs: Vec::new(), ..here.clone() };
                for (i, (on, name)) in names.iter().enumerate() {
                    if i > 0 {
                        p.runs.push(Run::with("\u{2003}\u{2003}", look(&other)));
                    }
                    p.runs.push(Run::with(*name, look(if *on { &here } else { &other })));
                }
                body.paragraphs.push(p);
            } else {
                for (on, name) in names {
                    let model = if on { &here } else { &other };
                    body.paragraphs.push(Paragraph { runs: vec![Run::with(name, look(model))], ..model.clone() });
                }
                if body.paragraphs.is_empty() {
                    body.paragraphs.push(Paragraph { runs: Vec::new(), ..here });
                }
            }
            out.text = Some(body);
        }
    }
    Some(out)
}

/// The deck fields a text box can show: `decktex.total` (the last slide's number),
/// `decktex.title`, `decktex.author` (File ▸ Properties) and `decktex.section` (the slide's).
pub const FIELDS: [&str; 4] = ["decktex.total", "decktex.title", "decktex.author", "decktex.section"];

/// The value of deck field `kind` on slide `index` of `pres`; `None` for another field.
pub fn field(pres: &Presentation, index: usize, kind: &str) -> Option<String> {
    match kind {
        "decktex.total" => Some(pres.slide_number(pres.slides.len().saturating_sub(1)).to_string()),
        "decktex.title" => Some(pres.props.title.clone()),
        "decktex.author" => Some(pres.props.author.clone()),
        "decktex.section" => {
            let slide = pres.slides.get(index)?;
            Some(current_section(pres, slide).and_then(|i| pres.sections.get(i)).map(|s| s.name.trim().to_owned()).unwrap_or_default())
        }
        _ => None,
    }
}

/// What slide `index`'s navigation and deck fields read from the deck beyond the slide itself:
/// its place, the title, speaker, slide count and numbering, and the sections. A slide drawn with
/// them is redrawn when this changes (a new title, a renamed section, a slide added elsewhere);
/// 0 for a slide that shows neither, so its picture is kept.
pub fn signature(pres: &Presentation, index: usize) -> u64 {
    use std::hash::{Hash, Hasher};
    let Some(slide) = pres.slides.get(index) else { return 0 };
    let Some(ctx) = crate::resolve::Ctx::for_slide(pres, slide) else { return 0 };
    let (show_layout, show_master) = crate::resolve::show_master_shapes(slide, ctx.layout);
    let mut uses = false;
    let mut look = |shapes: &[Shape]| {
        crate::walk(shapes, &mut |sh, _| {
            uses |= kind(sh).is_some()
                || sh.text.as_ref().is_some_and(|t| {
                    t.paragraphs.iter().flat_map(|p| &p.runs).any(|r| matches!(&r.kind, RunKind::Field { field } if field.starts_with("decktex.")))
                });
        });
    };
    look(&slide.shapes);
    if show_master {
        look(&ctx.master.shapes);
    }
    if show_layout && let Some(l) = ctx.layout {
        look(&l.shapes);
    }
    if !uses {
        return 0;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    index.hash(&mut h);
    pres.props.title.hash(&mut h);
    pres.props.author.hash(&mut h);
    pres.slides.len().hash(&mut h);
    pres.slide_number(pres.slides.len().saturating_sub(1)).hash(&mut h);
    for s in &pres.sections {
        s.name.hash(&mut h);
        s.slides.iter().for_each(|id| id.0.hash(&mut h));
    }
    h.finish()
}

/// `pres` for a reader without navigation shapes or deck fields (PowerPoint): each slide gets
/// its navigation as shapes of its own, under its other shapes, the templates are hidden, and deck
/// fields keep their values as text. `None` when `pres` uses neither.
pub fn baked(pres: &Presentation) -> Option<Presentation> {
    let templates = |shapes: &[Shape]| shapes.iter().any(|s| kind(s).is_some());
    let uses_nav = pres.masters.iter().any(|m| templates(&m.shapes) || m.layouts.iter().any(|l| templates(&l.shapes)));
    let mut uses_fields = false;
    let mut out = pres.clone();
    for i in 0..out.slides.len() {
        let slide = std::sync::Arc::clone(&out.slides[i]);
        let mut own = Vec::new();
        if uses_nav && let Some(ctx) = crate::resolve::Ctx::for_slide(pres, &slide) {
            let (show_layout, show_master) = crate::resolve::show_master_shapes(&slide, ctx.layout);
            let mut from: Vec<&Shape> = Vec::new();
            if show_master {
                from.extend(ctx.master.shapes.iter());
            }
            if show_layout && let Some(l) = ctx.layout {
                from.extend(l.shapes.iter());
            }
            for s in from {
                if let Some(mut shape) = on_slide(pres, &slide, s) {
                    shape.tags.retain(|(k, _)| k != TAG);
                    shape.id = crate::ShapeId(out.alloc_id()?);
                    own.push(shape);
                }
            }
        }
        let slide = std::sync::Arc::make_mut(&mut out.slides[i]);
        uses_fields |= fill_all(pres, i, &mut slide.shapes, 0);
        if !own.is_empty() {
            slide.shapes.splice(0..0, own);
        }
    }
    for m in &mut out.masters {
        let m = std::sync::Arc::make_mut(m);
        for sh in m.shapes.iter_mut().chain(m.layouts.iter_mut().flat_map(|l| l.shapes.iter_mut())) {
            if kind(sh).is_some() {
                sh.hidden = true;
            }
            uses_fields |= fill_fields(pres, 0, sh);
        }
    }
    (uses_nav || uses_fields).then_some(out)
}

/// [`fill_fields`] through `shapes` and the shapes of their groups.
fn fill_all(pres: &Presentation, index: usize, shapes: &mut [Shape], depth: usize) -> bool {
    let mut any = false;
    for sh in shapes.iter_mut().filter(|_| depth < 64) {
        any |= fill_fields(pres, index, sh);
        if let Some(children) = sh.children_mut() {
            any |= fill_all(pres, index, children, depth + 1);
        }
    }
    any
}

/// Write the values of `sh`'s deck fields on slide `index` into their runs' text; whether it has any.
fn fill_fields(pres: &Presentation, index: usize, sh: &mut Shape) -> bool {
    let mut any = false;
    for r in sh.text.iter_mut().flat_map(|t| t.paragraphs.iter_mut()).flat_map(|p| p.runs.iter_mut()) {
        if let crate::text::RunKind::Field { field: f } = &r.kind
            && let Some(v) = field(pres, index, f)
        {
            r.text = v;
            any = true;
        }
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults;
    use crate::text::RunProps;

    fn deck(sections: &[(&str, usize)]) -> Presentation {
        let theme = crate::theme::builtin_themes().remove(0);
        let mut p = defaults::blank_presentation(deckcraft_geom::Size::new(960.0, 540.0), theme, false);
        let layout = p.masters[0].layouts[0].id;
        for (name, count) in sections {
            let mut ids = Vec::new();
            for _ in 0..*count {
                let slide = defaults::new_slide(&mut p, layout).unwrap();
                ids.push(slide.id);
                p.slides.push(std::sync::Arc::new(slide));
            }
            p.sections.push(Section { name: (*name).into(), slides: ids });
        }
        p
    }

    fn bar(nav: Nav) -> Shape {
        let bold = RunProps { bold: Some(true), ..Default::default() };
        let body = TextBody {
            paragraphs: vec![
                Paragraph { runs: vec![Run::with("Current", bold)], ..Default::default() },
                Paragraph { runs: vec![Run::new("Other")], ..Default::default() },
            ],
            ..Default::default()
        };
        Shape {
            text: Some(body),
            xfrm: Some(deckcraft_geom::Xfrm { x: 0.0, y: 0.0, w: 900.0, h: 10.0, ..Default::default() }),
            tags: vec![(TAG.into(), nav.name().into())],
            ..Default::default()
        }
    }

    #[test]
    fn a_section_bar_lists_the_talks_sections_and_marks_the_slides_own() {
        let p = deck(&[("Default Section", 1), ("Motivation", 2), ("Results", 1)]);
        let row = |i: usize| on_slide(&p, &p.slides[i], &bar(Nav::Row)).and_then(|s| s.text).unwrap();
        let texts = |b: &TextBody| b.paragraphs[0].runs.iter().filter(|r| r.text.trim() != "").map(|r| r.text.clone()).collect::<Vec<_>>();
        let bold = |b: &TextBody| b.paragraphs[0].runs.iter().filter(|r| r.props.bold == Some(true)).map(|r| r.text.clone()).collect::<Vec<_>>();
        // The title slide's unnamed section is not listed, and nothing is marked on it.
        assert_eq!(texts(&row(0)), ["Motivation", "Results"]);
        assert!(bold(&row(0)).is_empty());
        assert_eq!(bold(&row(2)), ["Motivation"]);
        assert_eq!(bold(&row(3)), ["Results"]);
        let column = on_slide(&p, &p.slides[3], &bar(Nav::Column)).and_then(|s| s.text).unwrap();
        assert_eq!(column.paragraphs.len(), 2, "a side bar has a line per section");
        assert!(column.paragraphs[1].runs[0].props.bold == Some(true) && column.paragraphs[0].runs[0].props.bold != Some(true));
    }

    #[test]
    fn a_progress_bar_grows_through_the_talk_and_other_shapes_stay_as_they_are() {
        let p = deck(&[("A", 4)]);
        let w = |i: usize| on_slide(&p, &p.slides[i], &bar(Nav::Progress)).and_then(|s| s.xfrm).unwrap().w;
        assert!(w(0) > 0.0 && w(0) < w(1) && w(1) < w(3));
        assert!((w(3) - 900.0).abs() < 1e-9, "the last slide fills the bar");
        assert!(on_slide(&p, &p.slides[0], &Shape::default()).is_none());
    }

    #[test]
    fn a_powerpoint_copy_gets_each_slides_navigation_as_its_own_shapes() {
        let mut p = deck(&[("Motivation", 1), ("Results", 1)]);
        let id = crate::ShapeId(p.alloc_id().unwrap());
        std::sync::Arc::make_mut(&mut p.masters[0]).shapes.push(Shape { id, ..bar(Nav::Row) });
        let before: Vec<usize> = p.slides.iter().map(|s| s.shapes.len()).collect();
        let out = baked(&p).unwrap();
        for (i, s) in out.slides.iter().enumerate() {
            assert_eq!(s.shapes.len(), before[i] + 1);
            let own = &s.shapes[0];
            assert!(kind(own).is_none(), "a plain shape, under the slide's own");
            let bold: Vec<_> =
                own.text.iter().flat_map(|t| &t.paragraphs[0].runs).filter(|r| r.props.bold == Some(true)).map(|r| r.text.as_str()).collect();
            assert_eq!(bold, [p.sections[i].name.as_str()]);
        }
        assert!(out.masters[0].shapes.iter().filter(|s| kind(s).is_some()).all(|s| s.hidden), "the template no longer shows");
        assert!(out.validate().is_empty(), "{:?}", out.validate());
        assert!(baked(&deck(&[("A", 1)])).is_none(), "a deck without navigation is written as it is");
    }

    #[test]
    fn a_slide_is_redrawn_when_its_navigation_changes_and_others_are_left_alone() {
        let plain = deck(&[("A", 2), ("B", 1)]);
        let mut with_bar = plain.clone();
        std::sync::Arc::make_mut(&mut with_bar.masters[0]).shapes.push(bar(Nav::Row));
        // A slide that shows neither navigation nor deck fields keeps its picture whatever the deck does.
        let mut renamed = plain.clone();
        renamed.props.title = "Another talk".into();
        assert_eq!(signature(&plain, 1), 0);
        assert_eq!(signature(&renamed, 1), 0);
        // One that shows the section bar is redrawn when a section is renamed or the title changes.
        let before = signature(&with_bar, 1);
        let mut section = with_bar.clone();
        section.sections[1].name = "Renamed".into();
        let mut title = with_bar.clone();
        title.props.title = "Another talk".into();
        assert!(before != 0 && signature(&section, 1) != before && signature(&title, 1) != before);
    }

    #[test]
    fn deck_fields_give_the_slide_count_and_the_slides_section() {
        let mut p = deck(&[("Default Section", 1), ("Results", 2)]);
        p.props.title = "On delays".into();
        assert_eq!(field(&p, 0, "decktex.total").as_deref(), Some("3"));
        assert_eq!(field(&p, 0, "decktex.section").as_deref(), Some(""));
        assert_eq!(field(&p, 2, "decktex.section").as_deref(), Some("Results"));
        assert_eq!(field(&p, 0, "decktex.title").as_deref(), Some("On delays"));
        assert_eq!(field(&p, 0, "slidenum"), None);
    }
}
