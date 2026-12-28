use super::{DateTime, Fields, Rgba, ShapeId, Vec2, datetime};

/// Animation state of one shape during a slide show or preview.
#[derive(Clone, Debug)]
pub struct ShapeState {
    pub visible: bool,
    pub opacity: f64,
    /// Applied in slide space around the shape's centre: translation (pt), scale, rotation (deg).
    pub offset: Vec2,
    pub scale: (f64, f64),
    pub rotate: f64,
    /// Reveal clip in shape-local unit space (0..1): l, t, r, b.
    pub clip: Option<[f64; 4]>,
    /// Colour override for emphasis effects (fill).
    pub tint: Option<Rgba>,
    /// Fraction by which to reduce the saturation of the text colours.
    pub text_desaturation: f64,
    /// Per-paragraph states of by-paragraph text builds (paragraph index, state).
    pub paras: Vec<(usize, ParaState)>,
    /// Text colour override (overlay alerts).
    pub ink: Option<Rgba>,
}

impl Default for ShapeState {
    fn default() -> Self {
        ShapeState {
            visible: true,
            opacity: 1.0,
            offset: Vec2::ZERO,
            scale: (1.0, 1.0),
            rotate: 0.0,
            clip: None,
            tint: None,
            text_desaturation: 0.0,
            paras: vec![],
            ink: None,
        }
    }
}

impl From<deckcraft_anim::AnimState> for ShapeState {
    fn from(state: deckcraft_anim::AnimState) -> Self {
        ShapeState {
            visible: state.visible,
            opacity: state.opacity,
            offset: Vec2::new(state.offset_x, state.offset_y),
            scale: (state.scale_x, state.scale_y),
            rotate: state.rotate,
            clip: state.clip,
            tint: state.tint,
            text_desaturation: state.text_desaturation,
            paras: Vec::new(),
            ink: state.ink,
        }
    }
}

/// Animation state of one paragraph, relative to its shape.
#[derive(Clone, Copy, Debug)]
pub struct ParaState {
    pub visible: bool,
    pub opacity: f64,
    /// Translation in shape-local points.
    pub offset: Vec2,
    pub text_desaturation: f64,
    /// Text colour override (overlay alerts).
    pub ink: Option<Rgba>,
    /// Hidden and taking no room (beamer's `\only`).
    pub collapse: bool,
}

impl Default for ParaState {
    fn default() -> Self {
        ParaState { visible: true, opacity: 1.0, offset: Vec2::ZERO, text_desaturation: 0.0, ink: None, collapse: false }
    }
}

impl From<deckcraft_anim::AnimState> for ParaState {
    fn from(state: deckcraft_anim::AnimState) -> Self {
        ParaState {
            visible: state.visible,
            opacity: state.opacity,
            offset: Vec2::new(state.offset_x, state.offset_y),
            text_desaturation: state.text_desaturation,
            ink: state.ink,
            collapse: state.collapse,
        }
    }
}

pub struct RenderOpts<'a> {
    /// Pixels per point.
    pub scale: f64,
    /// Editor view: placeholder prompts and dashed placeholder outlines.
    pub edit: bool,
    /// Draw shapes marked hidden (Selection pane) — the editor hides them like the show does.
    pub show_hidden: bool,
    /// Per-shape animation state.
    pub state: Option<&'a dyn Fn(ShapeId) -> ShapeState>,
    /// Editor view: the placeholder prompts in the interface language. Called with the English
    /// prompt (`Click to add title`); `None` draws the English. A layout's own prompt text is
    /// presentation content and is drawn as authored.
    pub prompt: Option<&'a dyn Fn(&str) -> String>,
    /// Don't draw these shapes (being edited in place, drawn by the UI).
    pub skip: &'a [ShapeId],
    /// Hide the text of this shape (the UI draws it while editing).
    pub skip_text: Option<ShapeId>,
    /// Text being edited: replace its prompt with gray markers on empty list paragraphs.
    /// Ignored outside editor rendering.
    pub editing_text: Option<ShapeId>,
    /// Animated GIF pictures and how far into their play they are (seconds); others show frame 1.
    pub gif_times: &'a [(ShapeId, f64)],
    /// Worker threads (0 = this thread; required when effects use filters).
    pub threads: u16,
    /// Translate the slide within the output (pixels) and output size override.
    pub offset: (f64, f64),
    pub size: Option<(u32, u32)>,
    /// Draw a background colour outside the slide (output larger than slide).
    pub clear: Option<Rgba>,
    /// Show this text in every date field instead of the date.
    pub date_text: Option<String>,
    /// The local date and time date fields show (`None`: the system clock).
    pub now: Option<DateTime>,
    /// Leave the slide background out (neither the white underlay nor the background fill), so
    /// only what is on the slide is drawn over transparency: PNG export with a transparent
    /// background. Shapes filled with the background (`useBgFill`) still show it.
    pub transparent_background: bool,
}

impl Default for RenderOpts<'_> {
    fn default() -> Self {
        RenderOpts {
            scale: 1.0,
            edit: false,
            show_hidden: false,
            state: None,
            prompt: None,
            skip: &[],
            skip_text: None,
            editing_text: None,
            gif_times: &[],
            threads: 0,
            offset: (0.0, 0.0),
            size: None,
            clear: None,
            date_text: None,
            now: None,
            transparent_background: false,
        }
    }
}

#[derive(Clone)]
pub(crate) struct SlideFields {
    pub(crate) num: u32,
    /// Text for every date field instead of the date ([`RenderOpts::date_text`]).
    pub(crate) date: Option<String>,
    pub(crate) footer: String,
    /// The local date and time date fields show; `None`: they keep their saved text.
    pub(crate) now: Option<DateTime>,
    /// The deck fields' values on this slide ([`deckcraft_model::nav::FIELDS`]).
    pub(crate) deck: Vec<(&'static str, String)>,
}

impl SlideFields {
    pub(crate) fn new(num: u32, footer: String, opts: &RenderOpts) -> Self {
        SlideFields { num, date: opts.date_text.clone(), footer, now: opts.now.or_else(DateTime::now_local), deck: Vec::new() }
    }

    /// The fields of slide `index` of `pres`.
    pub(crate) fn for_slide(pres: &deckcraft_model::Presentation, index: usize, opts: &RenderOpts) -> Self {
        let deck = deckcraft_model::nav::FIELDS.iter().filter_map(|k| deckcraft_model::nav::field(pres, index, k).map(|v| (*k, v))).collect();
        SlideFields { deck, ..Self::new(pres.slide_number(index), pres.header_footer.footer_text.clone(), opts) }
    }
}

impl Fields for SlideFields {
    fn field(&self, kind: &str) -> Option<String> {
        self.field_in(kind, None)
    }

    fn field_in(&self, kind: &str, lang: Option<&str>) -> Option<String> {
        if kind == "slidenum" {
            return Some(self.num.to_string());
        }
        if datetime::is_date_field(kind) {
            // An automatic date: today's, in the format of its type. (A fixed date is plain text
            // in the slide's placeholder, not a field.)
            return self.date.clone().or_else(|| datetime::field_text(kind, lang, self.now?));
        }
        if kind == "footer" {
            return Some(self.footer.clone());
        }
        self.deck.iter().find(|(k, _)| *k == kind).map(|(_, v)| v.clone())
    }
}

/// How many clicks slide `i` of `pres` plays in a slide show: its overlay steps and animations.
pub fn show_steps(pres: &deckcraft_model::Presentation, i: usize) -> usize {
    pres.slides.get(i).map_or(0, |s| deckcraft_anim::Timeline::for_show(s, pres.slide_size.width, pres.slide_size.height).steps())
}

/// The state of each shape of slide `i` once `step` of its clicks have played, as the slide show
/// shows it then (for a page per step).
pub fn step_states(pres: &deckcraft_model::Presentation, i: usize, step: usize) -> impl Fn(ShapeId) -> ShapeState + use<> {
    let timeline =
        pres.slides.get(i).map(|s| deckcraft_anim::Timeline::for_show(s, pres.slide_size.width, pres.slide_size.height)).unwrap_or_default();
    move |id| {
        let shape = timeline.state(id, None, step, 0.0);
        ShapeState {
            paras: timeline.paragraph_targets(id).into_iter().map(|p| (p, ParaState::from(timeline.state(id, Some(p), step, 0.0)))).collect(),
            ..ShapeState::from(shape)
        }
    }
}
