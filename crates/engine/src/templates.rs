//! Original starter presentations for File › New.
//!
//! Each deck is a few slides of our own text on one of our themes. Nothing here is copied from
//! another product's templates.

use std::sync::Arc;

use deckcraft_geom::Size;
use deckcraft_model::text::{RunKind, TextBody};
use deckcraft_model::{Presentation, defaults};
use serde_json::Value;

use crate::Result;
use crate::cmd::{bad, slide::find_layout};

mod academic;
mod eeci;
mod zurich;

/// One slide of a starter: a layout, a title, text for each non-title placeholder in order, and
/// optional speaker notes.
pub struct SlideSeed {
    pub layout: &'static str,
    pub title: &'static str,
    pub bodies: &'static [&'static str],
    pub notes: &'static str,
}

/// A starter deck shown in the template gallery.
pub struct Starter {
    pub name: &'static str,
    pub summary: &'static str,
    pub theme: &'static str,
    pub slides: &'static [SlideSeed],
    /// Its own master styles and layouts, given to the new deck before its slides (`None`: the
    /// theme's default layouts).
    pub design: Option<fn(&mut Presentation, Size) -> Result<()>>,
}

const fn seed(layout: &'static str, title: &'static str, bodies: &'static [&'static str], notes: &'static str) -> SlideSeed {
    SlideSeed { layout, title, bodies, notes }
}

const STARTERS: &[Starter] = &[
    Starter {
        design: None,
        name: "Briefing",
        summary: "A weekly check-in: what changed, what's stuck, and who does the next thing",
        theme: "Harbor",
        slides: &[
            seed("title", "Weekly briefing", &["What changed, what's stuck, and what we do next"], "Open with what changed since last week."),
            seed(
                "titleAndContent",
                "This week's agenda",
                &["Shipped since last time\n\tOne concrete change\nStill open\n\tThe decision we need\nNext\n\tWho does it, and by when"],
                "",
            ),
            seed("sectionHeader", "Where we are", &["A short picture before the details"], ""),
            seed(
                "twoContent",
                "Done and next",
                &[
                    "Done\n\tThe change is in people's hands\n\tWe wrote down what we learned",
                    "Next\n\tPick the one risk to retire\n\tSay who owns it",
                ],
                "",
            ),
            seed("title", "See you next week", &["Bring one number and one question"], ""),
        ],
    },
    Starter {
        design: None,
        name: "Lesson",
        summary: "A short class that ends with the learner explaining the idea",
        theme: "Meadow",
        slides: &[
            seed("title", "How a lock works", &["A short lesson for people new to the idea"], ""),
            seed(
                "titleAndContent",
                "By the end",
                &["You can say what a lock protects\n\tAnd what it does not\nYou can sketch one in three steps"],
                "",
            ),
            seed("sectionHeader", "The idea", &["One metaphor, then the real thing"], ""),
            seed(
                "titleAndContent",
                "Three steps",
                &["Name the thing being shared\nDecide who may change it\nLeave it so the next person can tell"],
                "",
            ),
            seed("title", "Try it", &["Explain a lock to someone who has never seen one"], ""),
        ],
    },
    Starter {
        design: None,
        name: "Pitch",
        summary: "A ten-minute conversation about one promise, not a tour of features",
        theme: "Ember",
        slides: &[
            seed("title", "A quieter inbox", &["Ten minutes. One promise."], ""),
            seed(
                "titleAndContent",
                "The mess",
                &[
                    "People miss the one message that mattered\n\tIt arrived between newsletters\nThey spend the morning sorting\n\tAnd still feel behind",
                ],
                "",
            ),
            seed("sectionHeader", "A smaller promise", &["Show the one message. Hide the rest until asked."], ""),
            seed(
                "comparison",
                "Today and after",
                &[
                    "Today",
                    "The important note is buried\nFinding it takes a search",
                    "After",
                    "It sits at the top until you deal with it\nEverything else waits",
                ],
                "",
            ),
            seed("title", "The ask", &["Twenty people, two weeks, one question: did the right note surface?"], ""),
        ],
    },
    Starter {
        design: None,
        name: "Field Notes",
        summary: "What an outing set out to see, and what it actually found",
        theme: "Coral Reef",
        slides: &[
            seed("title", "Saturday on the ridge", &["What we went to see, and what we found"], ""),
            seed("titleAndContent", "Plan", &["Leave at dawn\n\tCold, clear, little wind\nWalk the west path\nBe back before dusk"], ""),
            seed("sectionHeader", "What we saw", &["Notes taken on the spot"], ""),
            seed(
                "twoContent",
                "Expected and found",
                &[
                    "Expected\n\tA clear view from the ridge\n\tThe creek on the map",
                    "Found\n\tLow cloud on the ridge\n\tThe creek, and a better pencil",
                ],
                "",
            ),
            seed("title", "Pack list for next time", &["Warmer gloves. A second pencil. The map that shows the creek."], ""),
        ],
    },
    Starter {
        design: None,
        name: "Quarterly",
        summary: "A report meant to be read aloud in half an hour",
        theme: "Paper",
        slides: &[
            seed("title", "Spring report", &["Read aloud in thirty minutes"], ""),
            seed(
                "titleAndContent",
                "Headlines",
                &["The waiting list got shorter\n\tBy the amount we promised\nTwo things slipped\n\tBoth have a new date"],
                "",
            ),
            seed("sectionHeader", "The numbers", &["Only the ones that change a decision"], ""),
            seed("titleAndContent", "What we will stop", &["The report nobody reads\nThe meeting that repeats the report"], ""),
            seed("title", "Questions we want", &["Where should the next quarter refuse work?"], ""),
        ],
    },
    Starter {
        design: None,
        name: "Evening Talk",
        summary: "A public talk the audience can check on the way home",
        theme: "Nocturne",
        slides: &[
            seed("title", "Lights out", &["A talk about how cities sleep"], ""),
            seed("titleAndContent", "Road map", &["Why the sky looks orange\nWhat a dark street is for\nOne change a block can make"], ""),
            seed("sectionHeader", "Look up", &["The part you can check on the way home"], ""),
            seed(
                "titleAndContent",
                "One change",
                &["Shield the lamp so light goes down\n\tNot into bedroom windows\nLeave a path you can still walk"],
                "",
            ),
            seed("title", "Walk home", &["Count the lamps you can see from your pillow"], ""),
        ],
    },
    Starter {
        design: Some(eeci::apply),
        name: "EECI",
        summary: "A lecture: a title and subtitle over a thin bar on each slide, and a main window for the content",
        theme: "EECI",
        slides: &[
            seed("title", "Course title", &["Lecture, place and date"], ""),
            seed("titleAndContent", "A slide title", &["Its subtitle", "A first point\n\tA detail\nA second point"], ""),
            seed("titleOnly", "A slide with free placement", &["Pictures, equations and diagrams go anywhere under the bar"], ""),
            seed("twoContent", "Two windows", &["Side by side", "On the left", "On the right"], ""),
            seed("sectionHeader", "The next part", &["What it covers"], ""),
        ],
    },
    Starter {
        design: Some(zurich::apply),
        name: "Zurich",
        summary: "A research talk: a band in the main colour along the top, bold titles under it, square list markers, and a title slide with a picture over a coloured panel",
        theme: "Zurich",
        slides: &[
            seed("title", "Title of the talk", &["Speaker\nInstitution\nEvent, place and date"], ""),
            seed("titleAndContent", "Motivation", &["A first point\n\tA detail\nA second point"], ""),
            seed("sectionHeader", "A first part", &["What it covers"], ""),
            seed("twoContent", "Two columns", &["On the left", "On the right"], ""),
            seed("titleOnly", "A slide with free placement", &[], ""),
        ],
    },
    Starter {
        design: Some(academic::section_bar),
        name: "Section Bar",
        summary: "A research talk with the sections in a dark band along the top, the current one in white, right-aligned titles over a rule, and the speaker and slide count at the foot",
        theme: "Section Bar",
        slides: &[
            seed("title", "Title of the talk", &["Speaker\nInstitution\nEvent, place and date"], ""),
            seed("sectionHeader", "Introduction", &["What this part covers"], ""),
            seed("titleAndContent", "Motivation", &["A first point\n\tA detail\nA second point"], ""),
            seed("sectionHeader", "Results", &["What this part covers"], ""),
            seed("twoContent", "Two columns", &["On the left", "On the right"], ""),
        ],
    },
    Starter {
        design: Some(academic::serif_seminar),
        name: "Serif Seminar",
        summary: "A seminar on a plain white page in Latin Modern Roman: large bold titles, a bold subtitle line, small triangle markers",
        theme: "Serif Seminar",
        slides: &[
            seed("title", "Title of the seminar", &["Speaker, institution\nSeminar, place and date"], ""),
            seed(
                "titleAndContent",
                "Aim of the talk",
                &["What this talk is (and isn't)", "Introductory: an overview of the ideas\nInteractive: please interrupt"],
                "",
            ),
            seed("titleAndContent", "A definition", &["In one sentence", "A first point\n\tA detail\nA second point"], ""),
            seed("sectionHeader", "The next part", &["What it covers"], ""),
            seed("titleOnly", "A slide with free placement", &[], ""),
        ],
    },
    Starter {
        design: Some(academic::sidebar),
        name: "Sidebar",
        summary: "A lecture with a band down the left that carries the title, the sections with the current one marked, and the speaker",
        theme: "Sidebar",
        slides: &[
            seed("title", "Title of the lecture", &["Speaker\nCourse, place and date"], ""),
            seed("sectionHeader", "Background", &["What this part covers"], ""),
            seed("titleAndContent", "Definitions", &["A first point\n\tA detail\nA second point"], ""),
            seed("sectionHeader", "Main result", &["What this part covers"], ""),
            seed("twoContent", "Two columns", &["On the left", "On the right"], ""),
        ],
    },
    Starter {
        design: Some(academic::info_footer),
        name: "Info Footer",
        summary: "A conference talk with titles on a rounded band and a footer of three boxes: speaker, talk title, and section with the slide count",
        theme: "Info Footer",
        slides: &[
            seed("title", "Title of the talk", &["Speaker\nInstitution\nConference, place and date"], ""),
            seed("sectionHeader", "Problem", &["What this part covers"], ""),
            seed("titleAndContent", "Setting", &["A first point\n\tA detail\nA second point"], ""),
            seed("sectionHeader", "Solution", &["What this part covers"], ""),
            seed("twoContent", "Two columns", &["On the left", "On the right"], ""),
        ],
    },
    Starter {
        design: Some(academic::progress_line),
        name: "Progress Line",
        summary: "A quiet talk on white with a thin line under each title that grows as the talk goes on",
        theme: "Progress Line",
        slides: &[
            seed("title", "Title of the talk", &["Speaker\nInstitution\nEvent, place and date"], ""),
            seed("titleAndContent", "Outline", &["Where we start\nWhat we show\nWhere it leads"], ""),
            seed("sectionHeader", "A first part", &["What it covers"], ""),
            seed("titleAndContent", "A result", &["A first point\n\tA detail\nA second point"], ""),
            seed("twoContent", "Two columns", &["On the left", "On the right"], ""),
        ],
    },
    Starter {
        design: Some(academic::chalkboard),
        name: "Chalkboard",
        summary: "A lecture on a dark board: chalk-yellow titles over a faint line, light text with dash markers",
        theme: "Chalkboard",
        slides: &[
            seed("title", "Title of the lecture", &["Speaker\nCourse, place and date"], ""),
            seed("titleAndContent", "Today", &["A first idea\n\tA detail\nA second idea"], ""),
            seed("sectionHeader", "A first part", &["What it covers"], ""),
            seed("twoContent", "Two columns", &["On the left", "On the right"], ""),
            seed("titleOnly", "A slide with free placement", &[], ""),
        ],
    },
];

/// The starter gallery, in the order File › New shows it.
pub fn starters() -> &'static [Starter] {
    STARTERS
}

/// Starters whose name, summary, theme or a slide title contains `query` (empty matches all).
pub fn matching(query: &str) -> Vec<&'static Starter> {
    let q = query.trim().to_lowercase();
    let hit = |text: &str| text.to_lowercase().contains(&q);
    starters()
        .iter()
        .filter(|t| q.is_empty() || hit(t.name) || hit(t.summary) || hit(t.theme) || t.slides.iter().any(|slide| hit(slide.title)))
        .collect()
}

pub fn find(name: &str) -> Option<&'static Starter> {
    let name = name.trim();
    starters().iter().find(|t| t.name.eq_ignore_ascii_case(name))
}

fn text_with_levels(text: &str) -> TextBody {
    let mut body = TextBody::from_text(text);
    for para in &mut body.paragraphs {
        let tabs = para.runs.first().map(|r| r.text.chars().take_while(|c| *c == '\t').count()).unwrap_or(0);
        if tabs > 0
            && let Some(run) = para.runs.first_mut()
        {
            run.text = run.text.trim_start_matches('\t').to_string();
            para.level = tabs.min(8) as u8;
        }
    }
    body
}

/// A new presentation filled with `name`'s slides. `size` is the slide size in points.
pub fn build(name: &str, size: Size) -> Result<Presentation> {
    let starter = find(name).ok_or_else(|| {
        let names = starters().iter().map(|t| t.name).collect::<Vec<_>>().join(", ");
        bad("file.new", format!("no template `{name}`; use {names}"))
    })?;
    let theme = deckcraft_model::theme::builtin_themes()
        .into_iter()
        .find(|t| t.name.eq_ignore_ascii_case(starter.theme))
        .ok_or_else(|| bad("file.new", format!("template `{}` names a missing theme `{}`", starter.name, starter.theme)))?;
    let mut doc = defaults::blank_presentation(size, theme, false);
    if let Some(design) = starter.design {
        design(&mut doc, size)?;
    }
    for seed in starter.slides {
        let key = Value::String(seed.layout.to_string());
        let layout = find_layout(&doc, &key, 0)
            .ok_or_else(|| bad("file.new", format!("template `{}` uses an unknown layout `{}`", starter.name, seed.layout)))?;
        let mut slide = defaults::new_slide(&mut doc, layout).ok_or_else(|| bad("file.new", crate::cmd::NO_ID_SPACE))?;
        if !seed.title.is_empty()
            && let Some(sh) = slide.shapes.iter_mut().find(|sh| sh.ph_type().is_some_and(|k| k.is_title()))
        {
            sh.text = Some(text_with_levels(seed.title));
        }
        let mut bodies = seed.bodies.iter();
        for sh in slide.shapes.iter_mut().filter(|sh| sh.ph_type().is_some_and(|k| !k.is_title())) {
            let Some(text) = bodies.next() else { break };
            if !text.is_empty() {
                sh.text = Some(text_with_levels(text));
            }
        }
        if bodies.next().is_some() {
            return Err(bad("file.new", format!("template `{}` has more text than the `{}` layout holds", starter.name, seed.layout)));
        }
        if !seed.notes.is_empty() {
            slide.notes = text_with_levels(seed.notes);
        }
        doc.slides.push(Arc::new(slide));
    }
    sections_for_navigation(&mut doc, starter);
    Ok(doc)
}

/// When the design shows the deck's sections (a list of them or the slide's own), each section header of the starter opens a section
/// named after it (the slides before it are in the unnamed first one), so the starter shows them.
fn sections_for_navigation(doc: &mut Presentation, starter: &Starter) {
    let section_field = |s: &deckcraft_model::Shape| {
        s.text
            .iter()
            .flat_map(|t| &t.paragraphs)
            .flat_map(|p| &p.runs)
            .any(|r| matches!(&r.kind, RunKind::Field { field } if field == "decktex.section"))
    };
    let shows = doc.masters.iter().any(|m| {
        m.shapes.iter().chain(m.layouts.iter().flat_map(|l| l.shapes.iter())).any(|s| deckcraft_model::nav::kind(s).is_some() || section_field(s))
    });
    if !shows || !starter.slides.iter().any(|s| s.layout == "sectionHeader") {
        return;
    }
    let mut sections = vec![deckcraft_model::Section { name: "Default Section".into(), slides: Vec::new() }];
    for (seed, slide) in starter.slides.iter().zip(&doc.slides) {
        if seed.layout == "sectionHeader" {
            sections.push(deckcraft_model::Section { name: seed.title.into(), slides: Vec::new() });
        }
        if let Some(last) = sections.last_mut() {
            last.slides.push(slide.id);
        }
    }
    sections.retain(|s| !s.slides.is_empty());
    doc.sections = sections;
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Session;

    fn body(doc: &Presentation, slide: usize, n: usize) -> (String, u8) {
        let para_slide = &doc.slides[slide];
        let text = para_slide
            .shapes
            .iter()
            .filter(|sh| sh.ph_type().is_some_and(|k| !k.is_title()))
            .nth(n)
            .and_then(|sh| sh.text.as_ref())
            .cloned()
            .unwrap_or_default();
        let level = text.paragraphs.get(1).map(|p| p.level).unwrap_or(0);
        (text.text(), level)
    }

    #[test]
    fn every_starter_opens_on_its_theme_and_is_a_clean_document() {
        let mut s = Session::new();
        for starter in starters() {
            s.execute("file.new", &json!({"template": starter.name.to_lowercase()})).unwrap();
            let st = s.active().unwrap();
            assert_eq!(st.doc.masters[0].theme.name, starter.theme, "{}", starter.name);
            assert_eq!(st.doc.slides.len(), starter.slides.len(), "{}", starter.name);
            assert_eq!(st.doc.slides[0].title(), starter.slides[0].title, "{}", starter.name);
            assert!(!st.is_dirty(), "{}", starter.name);
            assert!(st.history.undo.is_empty(), "{}", starter.name);
            assert_eq!(st.selection.slide, 0);
        }
        let listed = s.execute("file.templates", &json!({})).unwrap();
        assert_eq!(listed["templates"].as_array().map(Vec::len), Some(starters().len()));
    }

    #[test]
    fn briefing_keeps_notes_columns_and_outline_levels() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"template": "Briefing", "size": [800.0, 450.0]})).unwrap();
        let doc = &s.active().unwrap().doc;
        assert_eq!(doc.slide_size.width, 800.0);
        assert_eq!(doc.slides[0].notes_text(), "Open with what changed since last week.");
        let (agenda, level) = body(doc, 1, 0);
        assert!(agenda.contains("One concrete change"), "{agenda}");
        assert_eq!(level, 1);
        let (done, _) = body(doc, 3, 0);
        let (next, _) = body(doc, 3, 1);
        assert!(done.starts_with("Done"), "{done}");
        assert!(next.starts_with("Next"), "{next}");
    }

    #[test]
    fn pitch_comparison_fills_both_columns() {
        let doc = build("Pitch", defaults::WIDE).unwrap();
        assert_eq!(body(&doc, 3, 0).0, "Today");
        assert!(body(&doc, 3, 1).0.contains("buried"));
        assert_eq!(body(&doc, 3, 2).0, "After");
        assert!(body(&doc, 3, 3).0.contains("top"));
    }

    #[test]
    fn search_matches_name_summary_and_theme() {
        assert_eq!(matching("ridge").iter().map(|t| t.name).collect::<Vec<_>>(), vec!["Field Notes"]);
        assert_eq!(matching("nocturne").iter().map(|t| t.name).collect::<Vec<_>>(), vec!["Evening Talk"]);
        assert_eq!(matching("").len(), starters().len());
        assert!(matching("facet").is_empty());
    }

    #[test]
    fn unknown_blank_and_theme_are_refused() {
        let mut s = Session::new();
        let unknown = s.execute("file.new", &json!({"template": "Ion"})).unwrap_err();
        assert!(unknown.to_string().contains("Briefing"), "{unknown}");
        let both = s.execute("file.new", &json!({"template": "Lesson", "theme": "Harbor"})).unwrap_err();
        assert!(both.to_string().contains("not both"), "{both}");
        let blank = s.execute("file.new", &json!({"template": "Lesson", "blank": true})).unwrap_err();
        assert!(blank.to_string().contains("blank"), "{blank}");
        assert!(s.active().is_none());
    }

    #[test]
    fn a_starter_round_trips_through_pptx() {
        let doc = build("Evening Talk", defaults::WIDE).unwrap();
        let bytes = deckcraft_pptx::export(&doc).unwrap();
        let back = deckcraft_pptx::import(&bytes).unwrap();
        assert_eq!(back.slides.len(), doc.slides.len());
        for (before, after) in doc.slides.iter().zip(back.slides.iter()) {
            assert_eq!(after.title(), before.title());
        }
        assert!(back.slides[3].shapes.iter().any(|sh| sh.text.as_ref().is_some_and(|t| t.text().contains("bedroom"))));
    }

    #[test]
    fn eeci_slides_put_the_title_and_subtitle_over_the_bar_and_the_window_under_it() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"template": "EECI"})).unwrap();
        let doc = &s.active().unwrap().doc;
        let master = &doc.masters[0];
        let content = master.layouts.iter().find(|l| l.kind == deckcraft_model::LayoutType::TitleAndContent).unwrap();
        let top = |kind: deckcraft_model::PhType, idx: u32| {
            let x = content.shapes.iter().find(|s| s.ph.as_ref().is_some_and(|p| p.kind == kind && p.idx == idx)).and_then(|s| s.xfrm).unwrap();
            (x.y, x.y + x.h)
        };
        let bar = content.shapes.iter().find(|s| s.ph.is_none()).and_then(|s| s.xfrm).unwrap();
        let (title, subtitle, window) =
            (top(deckcraft_model::PhType::Title, 0), top(deckcraft_model::PhType::Body, 13), top(deckcraft_model::PhType::Obj, 1));
        assert!(title.1 <= subtitle.0 && subtitle.1 <= bar.y && bar.y <= window.0, "title, subtitle, bar, window from the top");
        assert!(bar.w >= doc.slide_size.width - 0.5, "the bar crosses the slide");
        // A content slide fills the header's subtitle and the window, and shows the bar behind them.
        let slide = &doc.slides[1];
        let texts: Vec<String> = slide.shapes.iter().filter_map(|s| s.text.as_ref()).map(|t| t.text()).collect();
        assert!(texts.iter().any(|t| t == "Its subtitle") && texts.iter().any(|t| t.contains("A first point")), "{texts:?}");
        let tex = crate::cmd::texexport::beamer(doc, "deck").tex;
        assert!(tex.contains("% Bar (drawing)"), "the bar is among the graphics behind the slides");
    }

    #[test]
    fn zurich_slides_have_the_band_over_the_title_and_square_markers_drawn_in_latex() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"template": "Zurich"})).unwrap();
        let doc = &s.active().unwrap().doc;
        let master = &doc.masters[0];
        // The band is the master's: every slide shows it, across the top, above the titles.
        let band = master.shapes.iter().find(|s| s.name == "Band").and_then(|s| s.xfrm).unwrap();
        let ph = |l: &deckcraft_model::Layout, kind: deckcraft_model::PhType| {
            l.shapes.iter().find(|s| s.ph.as_ref().is_some_and(|p| p.kind == kind)).and_then(|s| s.xfrm).unwrap()
        };
        let content = master.layouts.iter().find(|l| l.kind == deckcraft_model::LayoutType::TitleAndContent).unwrap();
        let (title, body) = (ph(content, deckcraft_model::PhType::Title), ph(content, deckcraft_model::PhType::Obj));
        assert!(band.w > doc.slide_size.width * 0.9 && band.y + band.h <= title.y && title.y + title.h <= body.y, "band, title, content");
        // The title slide: the picture under the band, the panel under it holding title and subtitle.
        let first = master.layouts.iter().find(|l| l.kind == deckcraft_model::LayoutType::Title).unwrap();
        let picture = ph(first, deckcraft_model::PhType::Picture);
        let panel = first.shapes.iter().find(|s| s.name == "Panel").and_then(|s| s.xfrm).unwrap();
        let (ctr, sub) = (ph(first, deckcraft_model::PhType::CtrTitle), ph(first, deckcraft_model::PhType::SubTitle));
        assert!(picture.y >= band.y + band.h - 0.5 && picture.y + picture.h <= panel.y + 0.5, "picture between band and panel");
        assert!([ctr, sub].iter().all(|x| x.y >= panel.y && x.y + x.h <= panel.y + panel.h), "the title's texts on the panel");
        let texts: Vec<String> = doc.slides[0].shapes.iter().filter_map(|s| s.text.as_ref()).map(|t| t.text()).collect();
        assert!(texts.iter().any(|t| t.starts_with("Speaker")), "the starter's speaker lines in the subtitle: {texts:?}");
        // LaTeX: the band behind the slides; square markers drawn, not left to a font without them.
        let tex = crate::cmd::texexport::beamer(doc, "deck").tex;
        assert!(tex.contains("% Band (drawing)"));
        let items: Vec<&str> = tex.lines().filter(|l| l.starts_with("\\item[")).collect();
        assert!(!items.is_empty() && items.iter().all(|l| l.contains("\\tikz")) && !tex.contains("\\item[■]"), "markers drawn");
        assert!(tex.contains("\\setlength{\\itemsep}"), "the space between items kept");
    }
    #[test]
    fn academic_designs_keep_content_clear_of_their_graphics_and_mark_each_slides_section() {
        let mut s = Session::new();
        for name in ["Section Bar", "Serif Seminar", "Sidebar", "Info Footer", "Progress Line", "Chalkboard"] {
            s.execute("file.new", &json!({"template": name})).unwrap();
            let doc = s.active().unwrap().doc.clone();
            let master = &doc.masters[0];
            let content = master.layouts.iter().find(|l| l.kind == deckcraft_model::LayoutType::TitleAndContent).unwrap();
            let body = content.shapes.iter().find(|sh| sh.ph_type() == Some(deckcraft_model::PhType::Obj)).and_then(|sh| sh.xfrm).unwrap();
            let graphics =
                master.shapes.iter().chain(&content.shapes).filter(|sh| sh.ph.is_none()).filter_map(|sh| sh.xfrm.map(|x| (sh.name.clone(), x)));
            for (what, g) in graphics {
                let apart = g.x + g.w <= body.x + 0.5 || body.x + body.w <= g.x + 0.5 || g.y + g.h <= body.y + 0.5 || body.y + body.h <= g.y + 0.5;
                assert!(apart, "{name}: the content area runs into “{what}”");
            }
            assert!(body.x >= 0.0 && body.y >= 0.0 && body.x + body.w <= doc.slide_size.width && body.y + body.h <= doc.slide_size.height, "{name}");
            // Designs that show sections get the starter's sections, and each slide marks its own.
            let navs: Vec<_> = master
                .shapes
                .iter()
                .chain(master.layouts.iter().flat_map(|l| &l.shapes))
                .filter(|sh| deckcraft_model::nav::kind(sh).is_some())
                .collect();
            if let Some(bar) = navs.iter().find(|sh| deckcraft_model::nav::kind(sh) != Some(deckcraft_model::nav::Nav::Progress)) {
                assert!(doc.sections.len() >= 3, "{name}: {:?}", doc.sections);
                let marked = |i: usize| {
                    let shown = deckcraft_model::nav::on_slide(&doc, &doc.slides[i], bar).and_then(|sh| sh.text).unwrap();
                    shown.paragraphs.iter().flat_map(|p| &p.runs).filter(|r| r.props.bold == Some(true)).map(|r| r.text.clone()).collect::<Vec<_>>()
                };
                let last = doc.slides.len() - 1;
                assert!(marked(0).is_empty() && marked(1).len() == 1 && marked(1) != marked(last), "{name}: {:?} {:?}", marked(1), marked(last));
            }
        }
    }
}
