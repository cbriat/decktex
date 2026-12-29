//! A presentation as a reveal.js presentation in one HTML file (File ▸ Export), to play in any
//! browser, offline. reveal.js 6.0.2 (MIT, `assets/revealjs`, recorded in ATTRIBUTION.md) is
//! written into the file unchanged.
//!
//! Each slide is a `<section>` of pictures drawn by DeckTeX's own renderer, so it looks exactly as
//! on the slides: the background, master graphics and every shape that does not change during the
//! slide are one picture; shapes that appear, change or go away with the clicks are pictures of
//! their own, one for each state, shown and hidden as reveal.js fragments (fades), in the order
//! the slide show plays them. Videos embedded in the deck play in the page, links stay
//! clickable, speaker notes go to reveal.js's speaker view (S), hidden slides stay hidden, and
//! transitions become the nearest reveal.js one. A main slide and its detail slides
//! ([`deckcraft_model::Slide::is_detail`]) are a vertical stack, and a click on a shape marked to
//! enlarge ([`deckcraft_model::Shape::enlarges`]) shows it full screen. reveal.js's own arrows show only
//! in the speaker view, so nothing covers the slides.

use std::collections::HashMap;
use std::fmt::Write as _;

use deckcraft_model::text::{Action, safe_url};
use deckcraft_model::{MediaItem, Presentation, Shape, ShapeId, ShapeKind, Slide};
use deckcraft_render::{Image, RenderOpts, ShapeState, SlidePart};

use super::base64_encode;

/// The reveal.js release written into exports.
pub const REVEAL_VERSION: &str = "6.0.2";
const REVEAL_JS: &[u8] = include_bytes!("../../../../assets/revealjs/reveal.js");
const NOTES_JS: &[u8] = include_bytes!("../../../../assets/revealjs/notes.js");
const SEARCH_JS: &[u8] = include_bytes!("../../../../assets/revealjs/search.js");
const ZOOM_JS: &[u8] = include_bytes!("../../../../assets/revealjs/zoom.js");
const RESET_CSS: &str = include_str!("../../../../assets/revealjs/reset.css");
const REVEAL_CSS: &str = include_str!("../../../../assets/revealjs/reveal.css");

/// CSS pixels per point: reveal.js lays the slide out at its size in CSS pixels and scales it to
/// the window.
const CSS_PX: f64 = 4.0 / 3.0;
/// Videos larger than this stay their first frame (the file would be unwieldy).
const MAX_VIDEO: usize = 100 << 20;
/// Clicks beyond this on one slide play as the last one.
const MAX_STEPS: usize = 400;
/// The width of the slide pictures in pixels unless asked otherwise.
pub const DEFAULT_WIDTH: u32 = 2560;

/// The HTML file and what could not be carried over, in words.
pub struct RevealExport {
    pub html: String,
    pub notes: Vec<String>,
}

/// `doc` as one reveal.js HTML file whose slide pictures are `width` pixels wide. Hidden slides are
/// left out of the file, as the PDF export leaves them out, unless `include_hidden` (then reveal.js
/// keeps them hidden while the presentation plays).
pub fn reveal(doc: &Presentation, width: u32, include_hidden: bool) -> RevealExport {
    let sw = finite_or(doc.slide_size.width, 960.0);
    let sh = finite_or(doc.slide_size.height, 540.0);
    let scale = f64::from(width.clamp(320, 7680)) / sw;
    let (w, h) = ((sw * CSS_PX).round(), (sh * CSS_PX).round());
    let mut out = Out { doc, scale, notes: Vec::new() };
    let shown: Vec<usize> = (0..doc.slides.len()).filter(|i| include_hidden || doc.slides.get(*i).is_some_and(|s| !s.hidden)).collect();
    // (A link to a slide left out goes nowhere.)
    let ids: HashMap<deckcraft_model::SlideId, usize> = shown.iter().filter_map(|&i| doc.slides.get(i).map(|s| (s.id, i))).collect();
    let mut sections = String::new();
    // A main slide and its detail slides are a vertical stack: → passes it by, ↓ goes down it.
    // (Among the slides written: a detail slide stacks under the slide written before it.)
    let detail = |k: usize| k > 0 && shown.get(k).and_then(|&i| doc.slides.get(i)).is_some_and(|s| s.is_detail());
    let mut stacked = false;
    for (k, &i) in shown.iter().enumerate() {
        let Some(slide) = doc.slides.get(i) else { continue };
        if !detail(k) {
            if stacked {
                sections.push_str("</section>\n");
            }
            stacked = detail(k + 1);
            if stacked {
                sections.push_str("<section>\n");
            }
        }
        out.slide(&mut sections, i, slide, (w, h), &ids);
    }
    if stacked {
        sections.push_str("</section>\n");
    }
    let title = if doc.props.title.trim().is_empty() { "Presentation" } else { doc.props.title.trim() };
    let mut html = String::with_capacity(sections.len() + 400_000);
    let _ = write!(
        html,
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"generator\" content=\"DeckTeX {} (reveal.js {REVEAL_VERSION})\">\n<title>{}</title>\n<style>\n{RESET_CSS}\n{REVEAL_CSS}\n{}</style>\n</head>\n<body>\n\
         <div class=\"reveal\"><div class=\"slides\">\n{sections}</div></div>\n",
        crate::product::VERSION,
        escape(title),
        OWN_CSS
    );
    for js in [REVEAL_JS, NOTES_JS, SEARCH_JS, ZOOM_JS] {
        // As data, so nothing in the scripts can end the page's <script> element early.
        let _ = writeln!(html, "<script src=\"data:text/javascript;base64,{}\"></script>", base64_encode(js));
    }
    let _ = write!(
        html,
        "<script>\nReveal.initialize({{width: {w}, height: {h}, margin: 0, minScale: 0.01, maxScale: 10, center: false, \
         transition: 'none', backgroundTransition: 'none', controls: 'speaker', controlsTutorial: false, progress: false, \
         slideNumber: false, hash: true, plugins: [RevealNotes, RevealSearch, RevealZoom]}});\n</script>\n</body>\n</html>\n"
    );
    RevealExport { html, notes: out.notes }
}

/// The page's own rules: slides are pictures placed where they are on the slide, on a dark
/// surround.
const OWN_CSS: &str = "html, body, .reveal-viewport { background: #111; }\n\
.reveal .slides { text-align: left; }\n\
.reveal .slides > section { height: 100%; padding: 0; }\n\
.reveal .dt { position: absolute; margin: 0; padding: 0; border: 0; max-width: none; max-height: none; }\n\
.reveal a.dt { display: block; }\n\
.reveal video.dt { object-fit: fill; }\n";

struct Out<'a> {
    doc: &'a Presentation,
    scale: f64,
    notes: Vec<String>,
}

/// Shapes drawn together: neighbours in drawing order that show and hide at the same clicks.
struct Group<'s> {
    shapes: Vec<&'s Shape>,
    /// The clicks during which they show: `from..to` (0: before the first click).
    runs: Vec<(usize, usize)>,
    /// An embedded video (alone in its group).
    video: Option<&'s MediaItem>,
    /// A shape a click enlarges (alone in its group): reveal.js shows it full screen.
    enlarge: bool,
}

impl<'a> Out<'a> {
    fn note(&mut self, text: &str) {
        if !self.notes.iter().any(|n| n == text) {
            self.notes.push(text.to_owned());
        }
    }

    fn slide(&mut self, html: &mut String, i: usize, slide: &Slide, (w, h): (f64, f64), ids: &HashMap<deckcraft_model::SlideId, usize>) {
        let doc = self.doc;
        let steps = deckcraft_render::show_steps(doc, i).min(MAX_STEPS) + 1;
        let states: Vec<_> = (0..steps).map(|s| deckcraft_render::step_states(doc, i, s)).collect();
        let foot = deckcraft_model::resolve::Ctx::for_slide(doc, slide).map(|c| deckcraft_model::footnote::foot(&c, slide)).unwrap_or_default();
        let shapes: Vec<&Shape> = slide.shapes.iter().filter(|s| !s.hidden).chain(foot.iter()).collect();
        // Group neighbours that show at the same clicks, in drawing order.
        let mut groups: Vec<Group> = Vec::new();
        for s in &shapes {
            let keys: Vec<Option<String>> = states
                .iter()
                .map(|f| {
                    let st = f(s.id);
                    shown(&st).then(|| format!("{st:?}"))
                })
                .collect();
            let runs = runs(&keys);
            if runs.is_empty() {
                continue;
            }
            let video = self.embedded_video(s);
            let enlarge = s.enlarges();
            match groups.last_mut() {
                Some(g) if video.is_none() && g.video.is_none() && !enlarge && !g.enlarge && g.runs == runs => g.shapes.push(s),
                _ => groups.push(Group { shapes: vec![s], runs, video, enlarge }),
            }
        }
        let mut attrs = format!(" id=\"s{}\"", i + 1);
        if slide.hidden {
            attrs.push_str(" data-visibility=\"hidden\"");
        }
        if let Some(t) = &slide.transition {
            let (kind, speed) = transition(&t.kind, t.duration_ms);
            let _ = write!(attrs, " data-transition=\"{kind}\"");
            if let Some(speed) = speed {
                let _ = write!(attrs, " data-transition-speed=\"{speed}\"");
            }
            if t.kind == "morph" {
                self.note("morph transitions play as fades");
            }
        }
        let _ = writeln!(html, "<section{attrs}>");
        let links = self.links(i, ids);
        // The backdrop with the shapes that never change: one picture, as large as the slide.
        let base = match groups.first() {
            Some(g) if g.video.is_none() && !g.enlarge && g.runs == [(0, steps)] => 1,
            _ => 0,
        };
        let drawn: Vec<ShapeId> = groups.iter().take(base).flat_map(|g| g.shapes.iter().map(|s| s.id)).collect();
        let skip: Vec<ShapeId> = shapes.iter().map(|s| s.id).filter(|id| !drawn.contains(id)).collect();
        let first = states.first().map(|f| f as &dyn Fn(ShapeId) -> ShapeState);
        let img = deckcraft_render::render_slide(doc, i, &RenderOpts { scale: self.scale, skip: &skip, state: first, ..Default::default() });
        let (mime, bytes) = opaque_picture(&img);
        let alt = alt_text(groups.iter().take(base).flat_map(|g| g.shapes.iter().copied()));
        let _ = writeln!(
            html,
            "<img class=\"dt\" src=\"data:{mime};base64,{}\" style=\"left: 0; top: 0; width: {w}px; height: {h}px;\" alt=\"{}\">",
            base64_encode(&bytes),
            escape(&alt)
        );
        for (id, a) in &links {
            if !shapes.iter().any(|s| s.id == *id) || drawn.contains(id) {
                html.push_str(a);
            }
        }
        for g in groups.iter().skip(base) {
            let mine: Vec<ShapeId> = g.shapes.iter().map(|s| s.id).collect();
            let skip: Vec<ShapeId> = shapes.iter().map(|s| s.id).filter(|id| !mine.contains(id)).collect();
            let alt = alt_text(g.shapes.iter().copied());
            // A shape a click enlarges: reveal.js's lightbox shows a sharper picture of it.
            let preview = if g.enlarge {
                deckcraft_render::render_shapes(doc, slide, &mine, 16.0)
                    .map(|img| format!(" data-preview-image=\"data:image/png;base64,{}\"", base64_encode(&img.to_png())))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            for &(from, to) in &g.runs {
                let state = states.get(from).map(|f| f as &dyn Fn(ShapeId) -> ShapeState);
                let img = deckcraft_render::render_slide_part(
                    doc,
                    i,
                    SlidePart::Content,
                    &RenderOpts { scale: self.scale, skip: &skip, state, ..Default::default() },
                );
                let mut inner = String::new();
                if let Some((pic, x, y)) = crop(&img) {
                    let _ = write!(
                        inner,
                        "<img class=\"dt\" src=\"data:image/png;base64,{}\"{preview} style=\"{}\" alt=\"{}\">",
                        base64_encode(&pic.to_png()),
                        self.place(f64::from(x), f64::from(y), f64::from(pic.width), f64::from(pic.height)),
                        escape(&alt)
                    );
                }
                if let (Some(media), Some(s)) = (g.video, g.shapes.first()) {
                    let b = shape_box(doc, slide, s);
                    let css = |v: f64| v * CSS_PX;
                    // Its first frame until it plays (a video shows nothing before it loads).
                    let poster = match &s.kind {
                        ShapeKind::Media(clip) => clip
                            .poster
                            .and_then(|id| doc.media.iter().find(|m| m.id == id))
                            .filter(|m| !m.data.is_empty())
                            .map(|m| format!(" poster=\"data:{};base64,{}\"", escape(&m.content_type), base64_encode(&m.data)))
                            .unwrap_or_default(),
                        _ => String::new(),
                    };
                    // The type from the file itself when the deck does not say (`video/unknown`). Browsers
                    // play QuickTime files with H.264 in them, but only when told they are MP4.
                    let declared = media.content_type.as_str();
                    let mime = match declared {
                        "video/mp4" | "video/webm" | "video/ogg" => declared,
                        _ => match super::insert::content_type(&media.name, &media.data) {
                            "video/quicktime" => "video/mp4",
                            t if t.starts_with("video/") => t,
                            _ => "video/mp4",
                        },
                    };
                    let _ = write!(
                        inner,
                        "<video class=\"dt\" src=\"data:{};base64,{}\"{poster} controls preload=\"metadata\" playsinline style=\"left: {:.2}px; top: {:.2}px; width: {:.2}px; height: {:.2}px;\"></video>",
                        escape(mime),
                        base64_encode(&media.data),
                        css(b.0),
                        css(b.1),
                        css(b.2),
                        css(b.3)
                    );
                }
                for (id, a) in &links {
                    if mine.contains(id) {
                        inner.push_str(a);
                    }
                }
                if !inner.is_empty() {
                    html.push_str(&fragments(inner, (from, to), steps));
                    html.push('\n');
                }
            }
        }
        let notes = slide.notes.text();
        if !notes.trim().is_empty() {
            html.push_str("<aside class=\"notes\">");
            for line in notes.lines() {
                let _ = write!(html, "<p>{}</p>", escape(line));
            }
            html.push_str("</aside>\n");
        }
        html.push_str("</section>\n");
    }

    /// Position and size in CSS pixels of a picture at `x`, `y` pixels in the slide's picture.
    fn place(&self, x: f64, y: f64, w: f64, h: f64) -> String {
        let k = CSS_PX / self.scale;
        format!("left: {:.2}px; top: {:.2}px; width: {:.2}px; height: {:.2}px;", x * k, y * k, w * k, h * k)
    }

    /// The video file of a video shape whose file is in the deck, if not too large to embed.
    fn embedded_video(&mut self, s: &Shape) -> Option<&'a MediaItem> {
        let ShapeKind::Media(clip) = &s.kind else { return None };
        if !clip.video {
            return None;
        }
        let media = self.doc.media.iter().find(|m| m.id == clip.media)?;
        if media.link.is_some() || media.data.is_empty() {
            self.note("online videos stay their first frame, with no link to play them");
            return None;
        }
        if media.data.len() > MAX_VIDEO {
            self.note("videos larger than 100 MB stay their first frame");
            return None;
        }
        Some(media)
    }

    /// Clickable areas over the links of slide `i`, with the shape each belongs to.
    fn links(&mut self, i: usize, ids: &HashMap<deckcraft_model::SlideId, usize>) -> Vec<(ShapeId, String)> {
        let doc = self.doc;
        let last = doc.slides.len();
        let mut out = Vec::new();
        for l in deckcraft_render::place_slide(doc, i).links {
            let (href, class, outside) = match &l.link.action {
                Action::Url { url } if safe_url(url) => (url.clone(), "", true),
                Action::Url { .. } => continue,
                Action::Slide { slide } => match ids.get(slide) {
                    Some(k) => (format!("#/s{}", k + 1), "", false),
                    None => continue,
                },
                Action::NextSlide => ("#".to_owned(), " navigate-next", false),
                Action::PreviousSlide => ("#".to_owned(), " navigate-prev", false),
                Action::FirstSlide => ("#/s1".to_owned(), "", false),
                Action::LastSlide => (format!("#/s{last}"), "", false),
                _ => {
                    self.note("links that end the show, run programs or play media do nothing");
                    continue;
                }
            };
            let r = l.rect;
            let target = if outside { " target=\"_blank\" rel=\"noopener\"" } else { "" };
            let title = if l.link.tooltip.is_empty() { String::new() } else { format!(" title=\"{}\"", escape(&l.link.tooltip)) };
            out.push((
                l.shape,
                format!(
                    "<a class=\"dt{class}\" href=\"{}\"{target}{title} style=\"left: {:.2}px; top: {:.2}px; width: {:.2}px; height: {:.2}px;\"></a>",
                    escape(&href),
                    r.x0 * CSS_PX,
                    r.y0 * CSS_PX,
                    r.width() * CSS_PX,
                    r.height() * CSS_PX
                ),
            ));
        }
        out
    }
}

/// The shape's box on the slide in points: left, top, width, height.
fn shape_box(doc: &Presentation, slide: &Slide, s: &Shape) -> (f64, f64, f64, f64) {
    let x = deckcraft_model::resolve::Ctx::for_slide(doc, slide).map(|c| deckcraft_model::resolve::xfrm(&c, s)).unwrap_or_default();
    (x.x, x.y, x.w, x.h)
}

/// Is a shape in this state drawn at all?
fn shown(st: &ShapeState) -> bool {
    st.visible && st.opacity > 0.001
}

/// The click ranges `from..to` during which a shape shows, each in one state (`keys`: its state
/// after each number of clicks, `None` when it does not show).
fn runs(keys: &[Option<String>]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    for k in 1..=keys.len() {
        if k == keys.len() || keys.get(k) != keys.get(start) {
            if keys.get(start).is_some_and(Option::is_some) {
                out.push((start, k));
            }
            start = k;
        }
    }
    out
}

/// `inner` shown from click `from` until click `to` of a slide with `steps` states: reveal.js
/// fragments (its index `k` plays at the slide's click `k + 1`).
fn fragments(inner: String, (from, to): (usize, usize), steps: usize) -> String {
    let mut s = inner;
    if to < steps {
        s = format!("<div class=\"fragment fade-out\" data-fragment-index=\"{}\">{s}</div>", to.saturating_sub(1));
    }
    if from > 0 {
        s = format!("<div class=\"fragment fade-in\" data-fragment-index=\"{}\">{s}</div>", from - 1);
    }
    s
}

/// The nearest reveal.js transition and speed to a slide transition.
fn transition(kind: &str, duration_ms: u32) -> (&'static str, Option<&'static str>) {
    let kind = match kind {
        "none" | "cut" | "" => "none",
        "push" | "cover" | "uncover" | "pan" | "conveyor" | "ferris" | "gallery" | "flythrough" => "slide",
        "zoom" | "warp" => "zoom",
        _ => "fade",
    };
    let speed = match duration_ms {
        0 => None,
        d if d <= 500 => Some("fast"),
        d if d >= 1500 => Some("slow"),
        _ => None,
    };
    (kind, speed)
}

/// The words of shapes, for screen readers and search: their text and picture descriptions.
fn alt_text<'a>(shapes: impl Iterator<Item = &'a Shape>) -> String {
    let mut parts: Vec<String> = Vec::new();
    for s in shapes {
        deckcraft_model::walk(std::slice::from_ref(s), &mut |sh, _| {
            if let Some(t) = &sh.text {
                let text = t.text();
                if !text.trim().is_empty() {
                    parts.push(text.split_whitespace().collect::<Vec<_>>().join(" "));
                }
            }
            // (A description that only repeats the picture's name, "Picture 3", says nothing.)
            if matches!(sh.kind, ShapeKind::Picture { .. }) && !sh.descr.trim().is_empty() && sh.descr.trim() != sh.name.trim() {
                parts.push(sh.descr.trim().to_owned());
            }
        });
    }
    parts.join(" · ")
}

/// A picture with no transparency: PNG keeps text sharp; JPEG when the picture is mostly
/// photograph and PNG would be much larger.
fn opaque_picture(img: &Image) -> (&'static str, Vec<u8>) {
    let png = img.to_png();
    if png.len() > 300_000 {
        let jpeg = img.to_jpeg(90);
        if !jpeg.is_empty() && jpeg.len() * 2 < png.len() {
            return ("image/jpeg", jpeg);
        }
    }
    ("image/png", png)
}

/// The part of `img` that is not transparent, with its top-left corner; `None` when all is.
fn crop(img: &Image) -> Option<(Image, u32, u32)> {
    let (w, h) = (img.width as usize, img.height as usize);
    let row_len = w.checked_mul(4)?;
    if row_len == 0 || img.pixels.len() < row_len.checked_mul(h)? {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for (y, row) in img.pixels.chunks_exact(row_len).take(h).enumerate() {
        for (x, px) in row.chunks_exact(4).enumerate() {
            if px.get(3).is_some_and(|a| *a != 0) {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    if x0 > x1 || y0 > y1 {
        return None;
    }
    let mut pixels = Vec::with_capacity((x1 - x0 + 1) * (y1 - y0 + 1) * 4);
    for row in img.pixels.chunks_exact(row_len).skip(y0).take(y1 - y0 + 1) {
        pixels.extend_from_slice(row.get(x0 * 4..(x1 + 1) * 4)?);
    }
    let pic = Image { width: (x1 - x0 + 1) as u32, height: (y1 - y0 + 1) as u32, pixels };
    Some((pic, x0 as u32, y0 as u32))
}

fn finite_or(v: f64, or: f64) -> f64 {
    if v.is_finite() && v > 0.0 { v } else { or }
}

/// Text for HTML text and attribute values.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use crate::Session;
    use serde_json::json;

    /// The `width: …px` of the first picture in `html`.
    fn first_width(html: &str) -> f64 {
        let at = html.find("width: ").unwrap() + 7;
        html[at..].split("px").next().unwrap().parse().unwrap()
    }

    #[test]
    fn a_deck_plays_in_reveal_js_slide_by_slide_and_click_by_click() {
        let mut s = Session::with_new();
        s.execute("insert.textBox", &json!({"rect": [40, 300, 300, 60], "text": "Comes on the first click"})).unwrap();
        s.execute("animation.add", &json!({"effect": "appear"})).unwrap();
        s.execute("slide.notes", &json!({"index": 0, "text": "Say <this> first"})).unwrap();
        s.execute("slide.new", &json!({})).unwrap();
        s.execute("slide.hide", &json!({"index": 1, "hidden": true})).unwrap();
        let doc = &s.doc().unwrap().doc;
        let html = reveal(doc, 640, true).html;
        let sections: Vec<&str> = html.split("<section").skip(1).collect();
        assert_eq!(sections.len(), doc.slides.len(), "a section a slide");
        let without = reveal(doc, 640, false).html;
        assert_eq!(without.matches("<section").count(), doc.slides.len() - 1, "the hidden slide is left out of the file");
        assert!(!without.contains("data-visibility"));
        let first = sections[0];
        // The slide as one picture, then the animated box as a picture of its own that fades in on
        // the first click, no larger than the box.
        let fragment = first.find("class=\"fragment fade-in\" data-fragment-index=\"0\"").expect("the click");
        assert!(first.find("<img").unwrap() < fragment, "the still picture is under the box");
        let slide_width = first_width(first);
        let box_width = first_width(&first[fragment..]);
        assert!(box_width < slide_width / 2.0, "the box's picture is the box: {box_width} of {slide_width}");
        assert!(first[fragment..].contains("alt=\"Comes on the first click\""), "its words are its description");
        assert!(first.contains("<aside class=\"notes\"><p>Say &lt;this&gt; first</p></aside>"), "notes for the speaker view");
        assert!(sections[1].contains("data-visibility=\"hidden\""), "a hidden slide stays hidden");
        assert!(!sections[1].contains("fragment"), "a slide with no clicks has none");
        // reveal.js plays it from the file itself, offline.
        assert!(html.contains("<script src=\"data:text/javascript;base64,") && html.contains("Reveal.initialize("));
    }

    #[test]
    fn detail_slides_stack_under_their_main_slide() {
        let mut s = Session::with_new();
        for _ in 0..3 {
            s.execute("slide.new", &json!({})).unwrap();
        }
        // Slides 2 and 3 (indices 1, 2) under slide 1; slide 4 a main slide again.
        for i in [1, 2] {
            s.execute("slide.detail", &json!({"index": i, "detail": true})).unwrap();
        }
        let html = reveal(&s.doc().unwrap().doc, 320, false).html;
        let slides = &html[html.find("<div class=\"slides\">").unwrap()..];
        let stack = slides.find("<section>\n<section id=\"s1\"").expect("slide 1 opens a stack");
        let close = slides[stack..].find("</section>\n</section>\n").expect("the stack closes") + stack;
        for n in 1..=3 {
            let at = slides.find(&format!("<section id=\"s{n}\"")).unwrap();
            assert!(stack < at && at < close, "slide {n} is in the stack");
        }
        assert!(slides.find("<section id=\"s4\"").unwrap() > close, "slide 4 is a column of its own");
    }

    #[test]
    fn a_picture_marked_to_enlarge_opens_full_screen() {
        let mut s = Session::with_new();
        let png = deckcraft_render::Image { width: 2, height: 2, pixels: vec![255; 16] }.to_png();
        let picture = json!({"data": base64_encode(&png), "name": "fig.png", "rect": [100, 100, 200, 150]});
        s.execute("insert.picture", &picture).unwrap();
        assert!(!reveal(&s.doc().unwrap().doc, 320, false).html.contains("data-preview-image=\"data:"), "pictures are not enlarged unless marked");
        s.execute("shape.enlargeInShow", &json!({"on": true})).unwrap();
        let html = reveal(&s.doc().unwrap().doc, 320, false).html;
        assert_eq!(html.matches("data-preview-image=\"data:image/png;base64,").count(), 1, "the marked picture, with a picture to enlarge");
    }

    #[test]
    fn the_html_export_writes_one_file() {
        let dir = std::env::temp_dir().join(format!("decktex-reveal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("talk.html");
        let mut s = Session::with_new();
        let r = s.execute("file.export", &json!({"path": path.to_string_lossy(), "width": 640})).unwrap();
        assert_eq!(r["path"], json!(path.to_string_lossy()));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "everything is in the one file");
        assert!(std::fs::read_to_string(&path).unwrap().starts_with("<!DOCTYPE html>"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
