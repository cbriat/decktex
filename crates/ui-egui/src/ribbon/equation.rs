//! The Equation tab: symbols and structures that put LaTeX into the equation being edited (or
//! start a new equation holding them), each shown as TeX typesets it.
//!
//! A template marks its empty places with `#`: inserted, the first takes the editor's selection
//! (if any) and the caret goes to the next empty one; a preview shows them as small squares.

use super::{Icon, SlideApp};
use craft::menu::ribbon::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button, IconButton};
use craft::ui::contract::{
    ActivateOn, Bind, BodyCx, CollectionEvent, Gap, PopupKind, Props as _, SelectMode, Show as _, ShowContainer as _, Trigger,
};
use craft::ui::contract::{MemoKey, MemoProps, ShowCollection as _};
use craft::ui::display::Picture;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::ThumbAspect;
use craft::ui::menu::Menu;
use craft::ui::pickers::{IconPicker, IconPickerGroup, IconPickerGroups, IconPickerItem, IconPickerSearch};
use craft::ui::popover::Popover;
use craft::ui::primitives::{Glyph, IconSpec};
use craft::ui::runtime::env::Word;
use craft::ui::style::UiTokens;
use craft::ui::tile_grid::{CaptionPlace, Tile, TileGrid};
use deckcraft_engine::tex;
use egui::{Color32, Painter, Rect, pos2, vec2};
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

/// A run of symbols under a heading.
struct Symbols {
    name: &'static str,
    items: &'static [&'static str],
}

/// A ribbon button and the templates its gallery offers.
struct Structures {
    name: &'static str,
    /// What the button shows.
    icon: &'static str,
    /// Previews in display style (big operators, integrals, limits).
    display: bool,
    items: &'static [Template],
}

/// What a gallery tile inserts, and what it shows when that is not the template itself.
struct Template {
    latex: &'static str,
    preview: Option<&'static str>,
}

const fn t(latex: &'static str) -> Template {
    Template { latex, preview: None }
}

const fn shown(latex: &'static str, preview: &'static str) -> Template {
    Template { latex, preview: Some(preview) }
}

/// The symbols always on the tab.
const COMMON: [&[&str]; 3] = [
    &[r"\alpha", r"\beta", r"\gamma", r"\delta", r"\varepsilon", r"\lambda", r"\mu", r"\omega", r"\pi", r"\infty"],
    &[r"\leq", r"\geq", r"\neq", r"\approx", r"\equiv", r"\in", r"\subseteq", r"\to", r"\Rightarrow", r"\mapsto"],
    &[r"\pm", r"\times", r"\cdot", r"\partial", r"\nabla", r"\forall", r"\exists", r"\mathbb{R}", r"\|", r"\dots"],
];

const SYMBOLS: &[Symbols] = &[
    Symbols {
        name: "Greek Lowercase",
        items: &[
            r"\alpha",
            r"\beta",
            r"\gamma",
            r"\delta",
            r"\epsilon",
            r"\varepsilon",
            r"\zeta",
            r"\eta",
            r"\theta",
            r"\vartheta",
            r"\iota",
            r"\kappa",
            r"\lambda",
            r"\mu",
            r"\nu",
            r"\xi",
            r"\pi",
            r"\varpi",
            r"\rho",
            r"\varrho",
            r"\sigma",
            r"\varsigma",
            r"\tau",
            r"\upsilon",
            r"\phi",
            r"\varphi",
            r"\chi",
            r"\psi",
            r"\omega",
        ],
    },
    Symbols {
        name: "Greek Uppercase",
        items: &[r"\Gamma", r"\Delta", r"\Theta", r"\Lambda", r"\Xi", r"\Pi", r"\Sigma", r"\Upsilon", r"\Phi", r"\Psi", r"\Omega"],
    },
    Symbols {
        name: "Operators",
        items: &[
            "+",
            "-",
            r"\pm",
            r"\mp",
            r"\times",
            r"\div",
            r"\cdot",
            r"\ast",
            r"\star",
            r"\circ",
            r"\bullet",
            r"\oplus",
            r"\ominus",
            r"\otimes",
            r"\oslash",
            r"\odot",
            r"\cap",
            r"\cup",
            r"\setminus",
            r"\wedge",
            r"\vee",
            r"\sqcap",
            r"\sqcup",
            r"\uplus",
            r"\dagger",
            r"\ddagger",
            r"\amalg",
            r"\wr",
        ],
    },
    Symbols {
        name: "Relations",
        items: &[
            "=",
            r"\neq",
            "<",
            ">",
            r"\leq",
            r"\geq",
            r"\leqslant",
            r"\geqslant",
            r"\ll",
            r"\gg",
            r"\prec",
            r"\succ",
            r"\preceq",
            r"\succeq",
            r"\sim",
            r"\simeq",
            r"\approx",
            r"\cong",
            r"\equiv",
            r"\doteq",
            r"\triangleq",
            r"\propto",
            r"\asymp",
            r"\perp",
            r"\parallel",
            r"\mid",
            r"\nmid",
            r"\models",
            r"\vdash",
            r"\dashv",
        ],
    },
    Symbols {
        name: "Sets and Logic",
        items: &[
            r"\in",
            r"\notin",
            r"\ni",
            r"\subset",
            r"\supset",
            r"\subseteq",
            r"\supseteq",
            r"\subsetneq",
            r"\supsetneq",
            r"\emptyset",
            r"\varnothing",
            r"\forall",
            r"\exists",
            r"\nexists",
            r"\neg",
            r"\land",
            r"\lor",
            r"\implies",
            r"\iff",
            r"\top",
            r"\bot",
            r"\mathbb{N}",
            r"\mathbb{Z}",
            r"\mathbb{Q}",
            r"\mathbb{R}",
            r"\mathbb{C}",
        ],
    },
    Symbols {
        name: "Arrows",
        items: &[
            r"\to",
            r"\gets",
            r"\leftrightarrow",
            r"\Leftarrow",
            r"\Rightarrow",
            r"\Leftrightarrow",
            r"\longrightarrow",
            r"\longleftarrow",
            r"\Longrightarrow",
            r"\Longleftrightarrow",
            r"\mapsto",
            r"\longmapsto",
            r"\uparrow",
            r"\downarrow",
            r"\updownarrow",
            r"\Uparrow",
            r"\Downarrow",
            r"\nearrow",
            r"\searrow",
            r"\swarrow",
            r"\nwarrow",
            r"\hookrightarrow",
            r"\hookleftarrow",
            r"\rightharpoonup",
            r"\rightleftharpoons",
            r"\leadsto",
        ],
    },
    Symbols {
        name: "Delimiters",
        items: &[
            "(",
            ")",
            "[",
            "]",
            r"\{",
            r"\}",
            r"\langle",
            r"\rangle",
            "|",
            r"\|",
            r"\lfloor",
            r"\rfloor",
            r"\lceil",
            r"\rceil",
            "/",
            r"\backslash",
        ],
    },
    Symbols {
        name: "Miscellaneous",
        items: &[
            r"\infty",
            r"\partial",
            r"\nabla",
            r"\hbar",
            r"\ell",
            r"\Re",
            r"\Im",
            r"\aleph",
            r"\wp",
            r"\prime",
            r"\angle",
            r"\triangle",
            r"\Box",
            r"\diamond",
            r"\checkmark",
            r"\dots",
            r"\cdots",
            r"\vdots",
            r"\ddots",
            r"^{\circ}",
        ],
    },
];

const STRUCTURES: &[Structures] = &[
    Structures {
        name: "Fraction",
        icon: r"\frac{x}{y}",
        display: false,
        items: &[
            t(r"\frac{#}{#}"),
            t(r"\dfrac{#}{#}"),
            t(r"\tfrac{#}{#}"),
            t(r"#/#"),
            t(r"\frac{\mathrm{d}#}{\mathrm{d}#}"),
            t(r"\frac{\partial #}{\partial #}"),
            t(r"\frac{\mathrm{d}^2 #}{\mathrm{d}#^2}"),
            t(r"\frac{\partial^2 #}{\partial # \partial #}"),
            t(r"\binom{#}{#}"),
            t(r"\cfrac{#}{# + \cfrac{#}{#}}"),
            t(r"\frac{1}{2}"),
        ],
    },
    Structures {
        name: "Script",
        icon: r"e^{x}",
        display: false,
        items: &[
            t(r"#^{#}"),
            t(r"#_{#}"),
            t(r"#_{#}^{#}"),
            t(r"{}_{#}^{#}#"),
            t(r"#^{\top}"),
            t(r"#^{-1}"),
            t(r"#^{*}"),
            t(r"#'"),
            t(r"#''"),
            t(r"x^{2}"),
            t(r"x_{i}"),
            t(r"x_{k+1}"),
            t(r"e^{#}"),
        ],
    },
    Structures {
        name: "Root",
        icon: r"\sqrt{x}",
        display: false,
        items: &[t(r"\sqrt{#}"), t(r"\sqrt[#]{#}"), t(r"\sqrt[3]{#}"), t(r"\sqrt{#^2 + #^2}"), t(r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}")],
    },
    Structures {
        name: "Integral",
        icon: r"\int_a^b",
        display: true,
        items: &[
            t(r"\int # \,\mathrm{d}#"),
            t(r"\int_{#}^{#} # \,\mathrm{d}#"),
            t(r"\int_{0}^{\infty} # \,\mathrm{d}#"),
            t(r"\int_{-\infty}^{\infty} # \,\mathrm{d}#"),
            t(r"\iint_{#} # \,\mathrm{d}#"),
            t(r"\iiint_{#} # \,\mathrm{d}#"),
            t(r"\oint_{#} # \,\mathrm{d}#"),
            t(r"\int_{#}^{#}"),
            t(r"\int"),
        ],
    },
    Structures {
        name: "Sum and Product",
        icon: r"\sum_{i}",
        display: true,
        items: &[
            t(r"\sum_{#}^{#} #"),
            t(r"\sum_{#} #"),
            t(r"\sum_{i=1}^{n} #"),
            t(r"\sum_{k=0}^{\infty} #"),
            t(r"\prod_{#}^{#} #"),
            t(r"\prod_{#} #"),
            t(r"\coprod_{#} #"),
            t(r"\bigcup_{#}^{#} #"),
            t(r"\bigcap_{#}^{#} #"),
            t(r"\bigoplus_{#} #"),
            t(r"\bigotimes_{#} #"),
            t(r"\bigvee_{#} #"),
            t(r"\bigwedge_{#} #"),
            t(r"\bigsqcup_{#} #"),
        ],
    },
    Structures {
        name: "Bracket",
        icon: r"\{x\}",
        display: false,
        items: &[
            t(r"\left( # \right)"),
            t(r"\left[ # \right]"),
            t(r"\left\{ # \right\}"),
            t(r"\left| # \right|"),
            t(r"\left\| # \right\|"),
            t(r"\left\langle # \right\rangle"),
            t(r"\left\lfloor # \right\rfloor"),
            t(r"\left\lceil # \right\rceil"),
            t(r"\left( # \,\middle|\, # \right)"),
            t(r"\left\{ # \;\middle|\; # \right\}"),
            t(r"\left. # \right|_{#}"),
            t(r"\left[ # , # \right]"),
            t(r"\left\langle # , # \right\rangle"),
            t(r"\overbrace{#}^{#}"),
            t(r"\underbrace{#}_{#}"),
        ],
    },
    Structures {
        name: "Function",
        icon: r"\sin\theta",
        display: false,
        items: &[
            t(r"\sin #"),
            t(r"\cos #"),
            t(r"\tan #"),
            t(r"\cot #"),
            t(r"\arcsin #"),
            t(r"\arccos #"),
            t(r"\arctan #"),
            t(r"\sinh #"),
            t(r"\cosh #"),
            t(r"\tanh #"),
            t(r"\exp #"),
            t(r"\ln #"),
            t(r"\log #"),
            t(r"\log_{#} #"),
            t(r"\det #"),
            t(r"\operatorname{tr} #"),
            t(r"\operatorname{rank} #"),
            t(r"\dim #"),
            t(r"\ker #"),
            t(r"\deg #"),
            t(r"\arg #"),
            t(r"\operatorname{sign} #"),
        ],
    },
    Structures {
        name: "Accent",
        icon: r"\hat{a}",
        display: false,
        items: &[
            t(r"\dot{#}"),
            t(r"\ddot{#}"),
            t(r"\dddot{#}"),
            t(r"\hat{#}"),
            t(r"\widehat{#}"),
            t(r"\tilde{#}"),
            t(r"\widetilde{#}"),
            t(r"\bar{#}"),
            t(r"\overline{#}"),
            t(r"\underline{#}"),
            t(r"\vec{#}"),
            t(r"\overrightarrow{#}"),
            t(r"\overleftarrow{#}"),
            t(r"\check{#}"),
            t(r"\breve{#}"),
            t(r"\mathring{#}"),
            t(r"\boxed{#}"),
        ],
    },
    Structures {
        name: "Letter Style",
        icon: r"\mathbb{R}",
        display: false,
        items: &[
            shown(r"\mathbf{#}", r"\mathbf{Ab}"),
            shown(r"\boldsymbol{#}", r"\boldsymbol{Ab\alpha}"),
            shown(r"\mathit{#}", r"\mathit{Ab}"),
            shown(r"\mathrm{#}", r"\mathrm{Ab}"),
            shown(r"\mathsf{#}", r"\mathsf{Ab}"),
            shown(r"\mathtt{#}", r"\mathtt{Ab}"),
            shown(r"\mathcal{#}", r"\mathcal{AB}"),
            shown(r"\mathbb{#}", r"\mathbb{AB}"),
            shown(r"\mathfrak{#}", r"\mathfrak{Ab}"),
            shown(r"\text{#}", r"\text{text}"),
            shown(r"\operatorname{#}", r"\operatorname{op}"),
        ],
    },
    Structures {
        name: "Limit",
        icon: r"\lim_{n}",
        display: true,
        items: &[
            t(r"\lim_{# \to #} #"),
            t(r"\lim_{n \to \infty} #"),
            t(r"\lim_{x \to 0} #"),
            t(r"\limsup_{# \to #} #"),
            t(r"\liminf_{# \to #} #"),
            t(r"\max_{#} #"),
            t(r"\min_{#} #"),
            t(r"\sup_{#} #"),
            t(r"\inf_{#} #"),
            t(r"\operatorname*{arg\,min}_{#} #"),
            t(r"\operatorname*{arg\,max}_{#} #"),
        ],
    },
    Structures {
        name: "Over and Under",
        icon: r"\overset{\Delta}{=}",
        display: false,
        items: &[
            t(r"\overset{#}{#}"),
            t(r"\underset{#}{#}"),
            t(r"\overset{\text{def}}{=}"),
            t(r"\triangleq"),
            t(r"\xrightarrow{#}"),
            t(r"\xleftarrow{#}"),
            t(r"\xrightarrow[#]{#}"),
            t(r"\xrightarrow{n \to \infty}"),
        ],
    },
    Structures {
        name: "Matrix",
        icon: r"\left(\begin{smallmatrix} a & b \\ c & d \end{smallmatrix}\right)",
        display: false,
        items: &[
            t(r"\begin{pmatrix} # & # \\ # & # \end{pmatrix}"),
            t(r"\begin{bmatrix} # & # \\ # & # \end{bmatrix}"),
            t(r"\begin{vmatrix} # & # \\ # & # \end{vmatrix}"),
            t(r"\begin{Vmatrix} # & # \\ # & # \end{Vmatrix}"),
            t(r"\begin{matrix} # & # \\ # & # \end{matrix}"),
            t(r"\begin{pmatrix} # & # & # \\ # & # & # \\ # & # & # \end{pmatrix}"),
            t(r"\begin{pmatrix} # \\ # \end{pmatrix}"),
            t(r"\begin{pmatrix} # \\ # \\ # \end{pmatrix}"),
            t(r"\begin{pmatrix} # & # \end{pmatrix}"),
            t(r"\begin{bmatrix} # & \cdots & # \\ \vdots & \ddots & \vdots \\ # & \cdots & # \end{bmatrix}"),
            t(r"\left[\begin{array}{c|c} # & # \\ \hline # & # \end{array}\right]"),
            t(r"\begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix}"),
            t(r"\left(\begin{smallmatrix} # & # \\ # & # \end{smallmatrix}\right)"),
        ],
    },
    Structures {
        name: "Cases and Lines",
        icon: r"\begin{cases} a \\ b \end{cases}",
        display: false,
        items: &[
            t(r"\begin{cases} # & \text{if } # \\ # & \text{otherwise} \end{cases}"),
            t(r"\begin{cases} # & # \\ # & # \end{cases}"),
            t(r"\begin{aligned} # &= # \\ &= # \end{aligned}"),
            t(r"\begin{aligned} # &= # \\ # &= # \end{aligned}"),
            t(r"\begin{gathered} # \\ # \end{gathered}"),
            t(r"\begin{array}{ll} # & # \\ # & # \end{array}"),
            t(r"\substack{# \\ #}"),
        ],
    },
];

/// `template` put in place of the characters `a..b` of `text` (character indices): the selected
/// characters go into its first empty place, the caret to the next one (or after the insertion).
/// A command never runs into a letter that follows it. Returns the text and the caret.
pub(crate) fn splice(text: &str, a: usize, b: usize, template: &str) -> (String, usize) {
    let chars: Vec<char> = text.chars().collect();
    let (a, b) = (a.min(b).min(chars.len()), a.max(b).min(chars.len()));
    let before: String = chars[..a].iter().collect();
    let selected: String = chars[a..b].iter().collect();
    let after: String = chars[b..].iter().collect();
    let mut ins = String::new();
    let mut caret = None;
    let mut selection = !selected.is_empty();
    for (i, part) in template.split('#').enumerate() {
        if i > 0 {
            if selection {
                ins.push_str(&selected);
                selection = false;
            } else if caret.is_none() {
                caret = Some(ins.chars().count());
            }
        }
        ins.push_str(part);
    }
    let ends_in_command = |s: &str| {
        let letters = s.chars().rev().take_while(char::is_ascii_alphabetic).count();
        letters > 0 && s.chars().rev().nth(letters) == Some('\\')
    };
    // `\alpha` then `x` must stay two tokens, whichever of them is new.
    let lead = if ends_in_command(&before) && ins.starts_with(|c: char| c.is_ascii_alphabetic()) { " " } else { "" };
    let caret = caret.unwrap_or_else(|| ins.chars().count());
    if ends_in_command(&ins) && after.starts_with(|c: char| c.is_ascii_alphabetic()) {
        ins.push(' ');
    }
    let at = a + lead.len() + caret;
    (format!("{before}{lead}{ins}{after}"), at)
}

/// What a template shows: its empty places as small squares.
fn preview(template: &str) -> String {
    template.replace('#', r"\square")
}

/// Puts `template` where the equation editor's caret is, or starts a new equation holding it.
fn pick(app: &mut SlideApp, ctx: &egui::Context, template: &str) {
    if app.dialogs.equation_open {
        crate::dialogs::insert_forms::equation::insert(ctx, template);
        return;
    }
    let (latex, caret) = splice("", 0, 0, template);
    if let Err(error) = app.run("text.insertEquation", json!({"latex": latex, "edit": true, "caret": caret})) {
        app.set_status(error);
    }
}

/// The preamble previews are typeset with: the deck's, in the face of its body text.
static PREAMBLE: LazyLock<Mutex<String>> = LazyLock::new(|| Mutex::new(tex::document::SANS_PREAMBLE.to_owned()));

fn set_preamble(app: &SlideApp) {
    let Some(doc) = app.session.active().map(|d| &d.doc) else { return };
    let sans = doc.masters.first().is_none_or(|m| tex::is_sans_family(&m.theme.fonts.minor.latin));
    let preamble = tex::equation_preamble(doc, sans);
    if let Ok(mut held) = PREAMBLE.lock()
        && *held != preamble
    {
        preamble.clone_into(&mut held);
    }
}

/// A typeset preview: white on transparent (painted tinted), with its size in TeX points.
#[derive(Clone)]
enum Preview {
    Ready { texture: egui::TextureHandle, size: egui::Vec2 },
    Failed,
}

#[derive(Clone, Default)]
struct Previews(Arc<Mutex<HashMap<(String, bool), Preview>>>);

const PIXELS_PER_POINT: f64 = 8.0;
const PAD: f64 = 0.5;

/// The preview of `latex`, asking TeX for it the first time; `None` while it is typeset.
fn preview_of(ctx: &egui::Context, latex: &str, display: bool) -> Option<Preview> {
    let cache = ctx.data_mut(|d| d.get_temp_mut_or_default::<Previews>(egui::Id::unique("deckcraft.equation.previews")).clone());
    let key = (latex.to_owned(), display);
    if let Some(found) = cache.0.lock().ok()?.get(&key) {
        return Some(found.clone());
    }
    let preamble = PREAMBLE.lock().ok()?.clone();
    let source = if display { format!(r"\displaystyle {latex}") } else { latex.to_owned() };
    let made = match tex::equation(&preamble, &source, 10.0, false) {
        tex::EqLookup::Pending => return None,
        tex::EqLookup::Failed(_) => Preview::Failed,
        tex::EqLookup::Typeset(boxed, _) => match deckcraft_render::render_tex(&boxed, PIXELS_PER_POINT, PAD, [255, 255, 255, 255]) {
            Some(image) => {
                let pixels = egui::ColorImage::from_rgba_premultiplied([image.width as usize, image.height as usize], &image.pixels);
                let options = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
                let texture = ctx.load_texture(format!("equation preview {latex}"), pixels, options);
                let size = vec2((boxed.width + 2.0 * PAD) as f32, (boxed.height + boxed.depth + 2.0 * PAD) as f32);
                Preview::Ready { texture, size }
            }
            None => Preview::Failed,
        },
    };
    cache.0.lock().ok()?.insert(key, made.clone());
    Some(made)
}

/// Paints `latex` as TeX typesets it, centred in `rect` in `color`, at a size that `rect`'s height
/// sets and shrunk to fit.
fn paint_tex(painter: &Painter, rect: Rect, latex: &str, display: bool, color: Color32) {
    match preview_of(painter.ctx(), latex, display) {
        Some(Preview::Ready { texture, size }) => {
            let base = rect.height() / 11.0;
            let scale = base.min(rect.width() * 0.94 / size.x).min(rect.height() * 0.94 / size.y);
            let shown = Rect::from_center_size(rect.center(), size * scale);
            painter.image(texture.id(), shown, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
        }
        Some(Preview::Failed) => {
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(rect.height() * 0.6), color);
        }
        None => {}
    }
}

/// A symbol or template as an icon.
struct TexGlyph {
    latex: &'static str,
    display: bool,
}

impl MemoProps for TexGlyph {
    fn key(&self, key: &mut MemoKey) {
        key.feed_hash(&self.latex);
        key.feed_hash(&self.display);
        // A preview that arrives repaints the icon.
        key.feed_hash(&tex::generation());
    }
}

impl Glyph for TexGlyph {
    fn paint(&self, painter: &Painter, _tokens: &UiTokens, rect: Rect, color: Color32, _mirrored: bool) {
        paint_tex(painter, rect.expand(rect.height() * 0.15), &preview(self.latex), self.display, color);
    }
}

static SYMBOL_GLYPHS: LazyLock<Vec<Vec<TexGlyph>>> =
    LazyLock::new(|| SYMBOLS.iter().map(|group| group.items.iter().map(|latex| TexGlyph { latex, display: false }).collect()).collect());

static COMMON_GLYPHS: LazyLock<Vec<Vec<TexGlyph>>> =
    LazyLock::new(|| COMMON.iter().map(|row| row.iter().map(|latex| TexGlyph { latex, display: false }).collect()).collect());

static STRUCTURE_GLYPHS: LazyLock<Vec<TexGlyph>> =
    LazyLock::new(|| STRUCTURES.iter().map(|s| TexGlyph { latex: s.icon, display: s.display }).collect());

/// The tab's groups.
pub(crate) fn equation(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    set_preamble(app);
    row.group(RibbonGroup::new("equation", tl!("Equation"), Icon::Equation.id().into()), |ui| {
        Button::command("text.insertEquation").label(tl!("In Line")).icon(Icon::Equation.id()).arrangement(Arrangement::Stacked).show(ui);
        Button::command(craft::keymap::CommandRef::with_params("text.insertEquation", json!({"display": true})))
            .label(tl!("Displayed"))
            .icon(Icon::Equation.id())
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
    row.group(RibbonGroup::new("convert", tl!("Convert"), Icon::Equation.id().into()), |ui| {
        Button::command(craft::keymap::CommandRef::with_params("text.convertMath", json!({"all": true})))
            .label(tl!("Office to LaTeX"))
            .icon(Icon::Equation.id())
            .arrangement(Arrangement::Stacked)
            .show(ui);
        Button::command("latex.editPreamble").label(tl!("Preamble")).icon(Icon::TextBox.id()).arrangement(Arrangement::Stacked).show(ui);
    });
    row.group(RibbonGroup::new("symbols", tl!("Symbols"), Icon::Symbol.id().into()), |ui| {
        let mut chosen = None;
        Stack::new().gap(Gap::None).show(ui, |ui, _| {
            for glyphs in COMMON_GLYPHS.iter() {
                Row::new().gap(Gap::None).show(ui, |ui, _| {
                    for glyph in glyphs {
                        if IconButton::new(IconSpec::glyph(glyph)).label(Word::plain(glyph.latex)).show(ui).response.clicked() {
                            chosen = Some(glyph.latex);
                        }
                    }
                });
            }
        });
        let more = Button::new(tl!("More Symbols")).icon(Icon::Symbol.id()).arrangement(Arrangement::Stacked).popup(PopupKind::Dialog).show(ui);
        Popover::new(tl!("Symbols"), Bind::kept()).overlay(|overlay| overlay.opened_by(&more.response, Trigger::Click)).show(ui, |ui, cx| {
            if let Some(latex) = symbol_picker(ui) {
                chosen = Some(latex);
                cx.request_close();
            }
        });
        if let Some(latex) = chosen {
            pick(app, ui.ctx(), latex);
        }
    });
    row.group(RibbonGroup::new("structures", tl!("Structures"), Icon::Equation.id().into()), |ui| {
        let mut chosen = None;
        for (structures, glyph) in STRUCTURES.iter().zip(STRUCTURE_GLYPHS.iter()) {
            let button = Button::new(tl!(structures.name))
                .picture(
                    ThumbAspect::SQUARE,
                    Picture::painter("", ThumbAspect::SQUARE, |cx, rect| {
                        paint_tex(&cx.painter, rect, glyph.latex, glyph.display, cx.ink());
                    }),
                )
                .arrangement(Arrangement::Stacked)
                .popup(PopupKind::Menu)
                .show(ui);
            Menu::new(tl!(structures.name)).opened_by(&button.response, Trigger::Click).show(ui, |ui, cx| {
                if let Some(latex) = structure_gallery(ui, cx, structures) {
                    chosen = Some(latex);
                    cx.request_close();
                }
            });
        }
        if let Some(latex) = chosen {
            pick(app, ui.ctx(), latex);
        }
    });
}

/// Every symbol, by heading, with a search by command name.
fn symbol_picker(ui: &mut egui::Ui) -> Option<&'static str> {
    let groups: Vec<IconPickerGroup<&'static str>> = SYMBOLS
        .iter()
        .zip(SYMBOL_GLYPHS.iter())
        .map(|(group, glyphs)| {
            IconPickerGroup::new(
                crate::i18n::t_flat(group.name),
                glyphs.iter().map(|glyph| IconPickerItem::new(glyph.latex, glyph.latex).icon(IconSpec::glyph(glyph))).collect(),
            )
        })
        .collect();
    IconPicker::new(tl!("Symbols"), Bind::given(None), &groups)
        .group_display(IconPickerGroups::FlatWhileSearching)
        .search(IconPickerSearch::KeepsQuery)
        .empty(tl!("No symbols match."))
        .max_rows(12)
        .columns(10)
        .show(ui)
        .picked
}

/// One button's templates as tiles.
fn structure_gallery(ui: &mut egui::Ui, cx: &mut BodyCx<'_>, structures: &'static Structures) -> Option<&'static str> {
    let _ = cx;
    let source = craft::behavior::keyed(structures.items, |item| item.latex).with_text(|item| item.latex.replace('#', "…").into());
    let aspect = ThumbAspect::new(16, 10);
    let out = TileGrid::new(tl!(structures.name))
        .id_salt(structures.name)
        .natural_height(true)
        .card_columns(4)
        .aspect(1.6)
        .caption(CaptionPlace::None)
        .select(SelectMode::Single)
        .activate(ActivateOn::Click)
        .slow_click_rename(false)
        .show_items(ui, &source, &mut |_, item| {
            let template = &structures.items[item.at];
            let shows = template.preview.map_or_else(|| preview(template.latex), str::to_owned);
            let display = structures.display;
            Tile::new(template.latex.replace('#', "…")).thumb(aspect, move |cx, rect| paint_tex(&cx.painter, rect, &shows, display, cx.ink()))
        });
    out.response.events.iter().find_map(|event| match event {
        CollectionEvent::Activate(key) => Some(*key),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::{STRUCTURES, SYMBOLS, splice};

    #[test]
    fn the_caret_lands_in_the_first_empty_place() {
        let (text, caret) = splice("a + ", 4, 4, r"\frac{#}{#}");
        assert!(text.starts_with("a + \\frac{"));
        assert_eq!(text.chars().nth(caret), Some('}'), "caret inside the first braces: {text} at {caret}");
        assert_eq!(text.chars().nth(caret - 1), Some('{'));
    }

    #[test]
    fn the_selection_goes_into_the_first_place_and_the_caret_into_the_next() {
        let (text, caret) = splice("1+x", 2, 3, r"\sqrt[#]{#}");
        assert!(text.contains(r"\sqrt[x]{}"), "{text}");
        let before: String = text.chars().take(caret).collect();
        assert!(before.ends_with(r"\sqrt[x]{"), "caret after the filled place: {before}");
    }

    #[test]
    fn a_command_never_runs_into_a_letter() {
        let (text, _) = splice("x", 0, 0, r"\alpha");
        assert!(text.starts_with(r"\alpha ") && text.ends_with('x'), "{text}");
        let (text, _) = splice(r"\alpha", 6, 6, "x");
        assert!(text.contains(r"\alpha x"), "{text}");
        let (text, _) = splice("x", 0, 0, r"\{");
        assert_eq!(text, r"\{x", "a symbol command is not a letter command");
    }

    #[test]
    fn a_symbol_without_places_puts_the_caret_after_it() {
        let (text, caret) = splice("ab", 1, 1, r"\leq");
        assert_eq!(text.chars().take(caret).collect::<String>(), r"a\leq");
    }

    #[test]
    fn every_entry_is_named_once_per_gallery() {
        for group in SYMBOLS {
            let mut seen = std::collections::HashSet::new();
            assert!(group.items.iter().all(|s| seen.insert(*s)), "a symbol twice in {}", group.name);
        }
        for s in STRUCTURES {
            let mut seen = std::collections::HashSet::new();
            assert!(s.items.iter().all(|t| seen.insert(t.latex)), "a template twice in {}", s.name);
        }
    }
}
