//! Drawings for the LaTeX export: autoshapes and connectors as TikZ paths (their outline, fill,
//! line, dashes and arrowheads), and charts as pgfplots axes (bar, column, line, area and scatter
//! charts, plain, stacked or percent) or TikZ pies. Each drawing is a `tikzpicture` as large as its
//! shape, in PostScript points with y down, so it sits in a `textblock*` at the shape's place.

use std::fmt::Write as _;

use deckcraft_color::Rgba;
use deckcraft_geom::preset::FillMode;
use deckcraft_geom::{BezPath, PathEl, Point};
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::resolve::{self, Ctx};
use deckcraft_model::style::{Dash, Fill, LineEnd};
use deckcraft_model::{Shape, ShapeKind};

/// A number as TikZ reads it (two decimals).
fn n(v: f64) -> String {
    let v = if v.is_finite() { (v * 100.0).round() / 100.0 } else { 0.0 };
    let s = format!("{v}");
    if s == "-0" { "0".to_owned() } else { s }
}

/// A colour as xcolor reads it inside TikZ options.
pub(super) fn color(c: Rgba) -> String {
    format!("{{rgb,255:red,{};green,{};blue,{}}}", c.r, c.g, c.b)
}

/// A colour's opacity option, when it is not opaque.
fn opacity(key: &str, c: Rgba) -> String {
    if c.a < 255 { format!(", {key}={}", n(f64::from(c.a) / 255.0)) } else { String::new() }
}

/// The solid colour a fill paints in: its colour, a gradient's first stop, a pattern's foreground.
fn fill_color(ctx: &Ctx, fill: &Fill, ph: Option<Rgba>) -> Option<Rgba> {
    match fill {
        Fill::Solid { color } => Some(ctx.color(color, ph)),
        Fill::Gradient(g) => g.stops.first().map(|s| ctx.color(&s.color, ph)),
        Fill::Pattern(p) => Some(ctx.color(&p.fg, ph)),
        Fill::None | Fill::Picture(_) | Fill::Group | Fill::Background => None,
    }
}

/// An arrowhead as `arrows.meta` names it.
fn arrow(end: &Option<LineEnd>) -> Option<&'static str> {
    match end.as_ref().map(|e| e.kind.as_str()) {
        Some("triangle") => Some("Triangle"),
        Some("stealth") => Some("Stealth"),
        Some("arrow") => Some("Straight Barb"),
        Some("diamond") => Some("Diamond"),
        Some("oval") => Some("Circle"),
        _ => None,
    }
}

/// A path in TikZ's syntax, its curves as Bézier controls (quadratic ones raised to cubic).
fn path_tikz(path: &BezPath) -> String {
    let mut out = String::new();
    let mut last = Point::ZERO;
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                let _ = write!(out, " ({},{})", n(p.x), n(p.y));
                last = p;
            }
            PathEl::LineTo(p) => {
                let _ = write!(out, " -- ({},{})", n(p.x), n(p.y));
                last = p;
            }
            PathEl::QuadTo(c, p) => {
                let c1 = last + (c - last) * (2.0 / 3.0);
                let c2 = p + (c - p) * (2.0 / 3.0);
                let _ = write!(out, " .. controls ({},{}) and ({},{}) .. ({},{})", n(c1.x), n(c1.y), n(c2.x), n(c2.y), n(p.x), n(p.y));
                last = p;
            }
            PathEl::CurveTo(c1, c2, p) => {
                let _ = write!(out, " .. controls ({},{}) and ({},{}) .. ({},{})", n(c1.x), n(c1.y), n(c2.x), n(c2.y), n(p.x), n(p.y));
                last = p;
            }
            PathEl::ClosePath => out.push_str(" -- cycle"),
        }
    }
    out
}

/// An autoshape's or connector's outline as a TikZ picture `w`×`h` points, or `None` when it
/// paints nothing (no fill and no line).
pub(super) fn shape(ctx: &Ctx, shape: &Shape, w: f64, h: f64) -> Option<String> {
    if !matches!(shape.kind, ShapeKind::Shape | ShapeKind::Connector { .. }) {
        return None;
    }
    let geometry = deckcraft_render::shape_geometry(shape, w, h);
    let (fill_spec, fill_ph) = resolve::fill(ctx, shape);
    let fill = fill_spec.as_ref().and_then(|f| fill_color(ctx, f, fill_ph));
    let (shading, fading) = match &fill_spec {
        Some(f) => shading(ctx, f, fill_ph, &format!("dcfade{}", shape.id.0)).unzip(),
        None => (None, None),
    };
    let fading = fading.unwrap_or_default();
    let (line, line_ph) = resolve::line(ctx, shape);
    let stroke = line.fill.as_ref().and_then(|f| fill_color(ctx, f, line_ph));
    if fill.is_none() && stroke.is_none() {
        return None;
    }
    let width = line.width.unwrap_or(0.75).max(0.1);
    // Dashes in multiples of the line width, as DrawingML gives them.
    let dash = match line.dash.as_ref().map(Dash::pattern) {
        Some(p) if p.len() >= 2 => {
            let parts: Vec<String> =
                p.chunks(2).map(|c| format!("on {}bp off {}bp", n(c[0] * width), n(c.get(1).copied().unwrap_or(c[0]) * width))).collect();
            format!(", dash pattern={}", parts.join(" "))
        }
        _ => String::new(),
    };
    // DrawingML's head end is at the path's start, its tail end at the path's end.
    let arrows = match (arrow(&line.head), arrow(&line.tail)) {
        (None, None) => String::new(),
        (a, b) => format!(", {{{}}}-{{{}}}", a.unwrap_or(""), b.unwrap_or("")),
    };
    let x = shape.xfrm.unwrap_or_default();
    let mut out = fading;
    let _ = writeln!(out, "\\begin{{tikzpicture}}[x=1bp,y=-1bp]");
    let _ = writeln!(out, "\\useasboundingbox (0,0) rectangle ({},{});", n(w), n(h));
    let mut scope = Vec::new();
    if x.rot != 0.0 {
        scope.push(format!("rotate around={{{}:({},{})}}", n(-x.rot), n(w / 2.0), n(h / 2.0)));
    }
    if x.flip_h || x.flip_v {
        scope.push(format!(
            "shift={{({},{})}}, xscale={}, yscale={}, shift={{({},{})}}",
            n(w / 2.0),
            n(h / 2.0),
            if x.flip_h { -1 } else { 1 },
            if x.flip_v { -1 } else { 1 },
            n(-w / 2.0),
            n(-h / 2.0)
        ));
    }
    if !scope.is_empty() {
        let _ = writeln!(out, "\\begin{{scope}}[{}]", scope.join(", "));
    }
    for sub in &geometry.paths {
        let mut opts = Vec::new();
        let painted_fill = match (sub.fill, fill) {
            (FillMode::None, _) | (_, None) => None,
            // The lighter and darker faces (cubes, bevels): the colour mixed with white or black.
            (mode, Some(c)) => Some(color(match mode {
                FillMode::Lighten => mix(c, 255, 0.4),
                FillMode::LightenLess => mix(c, 255, 0.2),
                FillMode::Darken => mix(c, 0, 0.4),
                FillMode::DarkenLess => mix(c, 0, 0.2),
                _ => c,
            })),
        };
        if let (Some(f), Some(c)) = (&painted_fill, fill) {
            match (&shading, sub.fill) {
                (Some(sh), FillMode::Norm) => opts.push(sh.clone()),
                _ => opts.push(format!("fill={f}{}", opacity("fill opacity", c))),
            }
        }
        if let (true, Some(c)) = (sub.stroke, stroke) {
            opts.push(format!("draw={}, line width={}bp{dash}{arrows}{}", color(c), n(width), opacity("draw opacity", c)));
        }
        if opts.is_empty() {
            continue;
        }
        if sub.even_odd {
            opts.push("even odd rule".to_owned());
        }
        let _ = writeln!(out, "\\path[{}]{};", opts.join(", "), path_tikz(&sub.path));
    }
    if !scope.is_empty() {
        out.push_str("\\end{scope}\n");
    }
    out.push_str("\\end{tikzpicture}\n");
    Some(out)
}

/// A gradient as TikZ shading options from its first to its last stop, and, when a stop sees
/// through, the fading `name` of the same direction that the options use (defined first).
fn shading(ctx: &Ctx, fill: &Fill, ph: Option<Rgba>, name: &str) -> Option<(String, String)> {
    let Fill::Gradient(g) = fill else { return None };
    let (first, last) = (g.stops.first()?, g.stops.last()?);
    if g.stops.len() < 2 {
        return None;
    }
    if g.stops.len() > 2 {
        return stops_shading(ctx, g, ph, name);
    }
    let (a, b) = (ctx.color(&first.color, ph), ctx.color(&last.color, ph));
    let clear = |c: Rgba| n(100.0 - f64::from(c.a) * 100.0 / 255.0);
    let faded = a.a < 255 || b.a < 255;
    let mut fading = String::new();
    let options = match &g.shape {
        // DrawingML's angle runs clockwise from left-to-right; TikZ's from top-to-bottom, anticlockwise.
        deckcraft_model::style::GradientShape::Linear { angle, .. } => {
            let turn = n(90.0 - angle);
            let mut o = format!("top color={}, bottom color={}, shading angle={turn}", color(a), color(b));
            if faded {
                fading = format!("\\tikzfading[name={name}, top color=transparent!{}, bottom color=transparent!{}]\n", clear(a), clear(b));
                o.push_str(&format!(", path fading={name}, fading angle={turn}"));
            }
            o
        }
        deckcraft_model::style::GradientShape::Path { .. } => {
            let mut o = format!("inner color={}, outer color={}", color(a), color(b));
            if faded {
                fading = format!("\\tikzfading[name={name}, inner color=transparent!{}, outer color=transparent!{}]\n", clear(a), clear(b));
                o.push_str(&format!(", path fading={name}"));
            }
            o
        }
    };
    Some((options, fading))
}

/// A gradient of more than two stops as a shading of its own, declared with PGF, with a fading
/// of the same stops where one sees through: the options that use them, and the declarations
/// (written first). TikZ lays a shading's middle half (25bp to 75bp of its 100bp) over the
/// path, so the stops go there, the end colours carried out to the edges; fadings alike.
fn stops_shading(ctx: &Ctx, g: &deckcraft_model::style::Gradient, ph: Option<Rgba>, name: &str) -> Option<(String, String)> {
    let mut stops: Vec<(f64, Rgba)> =
        g.stops.iter().map(|s| (if s.pos.is_finite() { s.pos.clamp(0.0, 1.0) } else { 0.0 }, ctx.color(&s.color, ph))).collect();
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (&(_, first), &(_, last)) = (stops.first()?, stops.last()?);
    let rgb = |c: Rgba| format!("({},{},{})", n(f64::from(c.r) / 255.0), n(f64::from(c.g) / 255.0), n(f64::from(c.b) / 255.0));
    let grey = |c: Rgba| {
        let o = n(f64::from(c.a) / 255.0);
        format!("({o},{o},{o})")
    };
    let faded = stops.iter().any(|(_, c)| c.a < 255);
    let (shade, alpha) = (format!("{name}shade"), format!("{name}alpha"));
    let mut decl = String::new();
    let options = match &g.shape {
        // Vertical: PGF's positions run bottom to top, the first stop at the top (as TikZ's top
        // colour), turned as the two-stop gradients are.
        deckcraft_model::style::GradientShape::Linear { angle, .. } => {
            let spec = |paint: &dyn Fn(Rgba) -> String| {
                let mut parts = vec![format!("rgb(0bp)={}", paint(last))];
                parts.extend(stops.iter().rev().map(|&(p, c)| format!("rgb({}bp)={}", n(75.0 - 50.0 * p), paint(c))));
                parts.push(format!("rgb(100bp)={}", paint(first)));
                parts.join("; ")
            };
            let turn = n(90.0 - angle);
            let _ = writeln!(decl, "\\pgfdeclareverticalshading{{{shade}}}{{100bp}}{{{}}}", spec(&rgb));
            let mut o = format!("shading={shade}, shading angle={turn}");
            if faded {
                let _ = writeln!(decl, "\\pgfdeclareverticalshading{{{alpha}}}{{100bp}}{{{}}}", spec(&grey));
                let _ = writeln!(decl, "\\pgfdeclarefading{{{name}}}{{\\pgfuseshading{{{alpha}}}}}");
                o.push_str(&format!(", path fading={name}, fading angle={turn}"));
            }
            o
        }
        // Radial: from the centre (0bp) to the edge (25bp).
        deckcraft_model::style::GradientShape::Path { .. } => {
            let spec = |paint: &dyn Fn(Rgba) -> String| {
                let mut parts: Vec<String> = stops.iter().map(|&(p, c)| format!("rgb({}bp)={}", n(25.0 * p), paint(c))).collect();
                parts.push(format!("rgb(50bp)={}", paint(last)));
                parts.join("; ")
            };
            let _ = writeln!(decl, "\\pgfdeclareradialshading{{{shade}}}{{\\pgfpoint{{0bp}}{{0bp}}}}{{{}}}", spec(&rgb));
            let mut o = format!("shading={shade}");
            if faded {
                let _ = writeln!(decl, "\\pgfdeclareradialshading{{{alpha}}}{{\\pgfpoint{{0bp}}{{0bp}}}}{{{}}}", spec(&grey));
                let _ = writeln!(decl, "\\pgfdeclarefading{{{name}}}{{\\pgfuseshading{{{alpha}}}}}");
                o.push_str(&format!(", path fading={name}"));
            }
            o
        }
    };
    Some((options, decl))
}

/// Rectangle (x0, y0)–(x1, y1) painted with `fill`: the fading it needs (defined first, as
/// `name`) and its `\\path` line; `None` when the fill paints nothing.
pub(super) fn paint_rect(ctx: &Ctx, fill: &Fill, ph: Option<Rgba>, (x0, y0, x1, y1): (f64, f64, f64, f64), name: &str) -> Option<(String, String)> {
    let (options, fading) = match shading(ctx, fill, ph, name) {
        Some(s) => s,
        None => {
            let c = fill_color(ctx, fill, ph).filter(|c| c.a > 0)?;
            (format!("fill={}{}", color(c), opacity("fill opacity", c)), String::new())
        }
    };
    Some((fading, format!("\\path[{options}] ({},{}) rectangle ({},{});\n", n(x0), n(y0), n(x1), n(y1))))
}

/// A slide background `fill` (not a picture) as a TikZ picture of the whole `w`×`h` page, or `None`
/// when it paints nothing a white page does not already show.
pub(super) fn background(ctx: &Ctx, fill: &Fill, ph: Option<Rgba>, w: f64, h: f64, name: &str) -> Option<String> {
    if matches!(fill, Fill::Solid { .. }) && fill_color(ctx, fill, ph).is_some_and(|c| (c.r, c.g, c.b, c.a) == (255, 255, 255, 255)) {
        return None;
    }
    let (mut out, path) = paint_rect(ctx, fill, ph, (0.0, 0.0, w, h), name)?;
    let _ = writeln!(out, "\\begin{{tikzpicture}}[x=1bp,y=-1bp]");
    out.push_str(&path);
    out.push_str("\\end{tikzpicture}\n");
    Some(out)
}

/// A table cell's text for [`table`].
pub(super) struct TableText {
    pub latex: String,
    pub anchor: Option<deckcraft_model::text::Anchor>,
    /// Left, right, top and bottom margins.
    pub margins: [f64; 4],
}

/// A table drawn as the slide shows it, `cells` (rectangle, paint, borders) at DeckCraft's row
/// heights: the fills behind it, each cell's fill, its borders, then each cell's `text` (one per
/// cell) as a node in the cell. Fadings are named after `name`.
pub(super) fn table(
    ctx: &Ctx,
    backgrounds: &[(Fill, Option<Rgba>)],
    cells: &[deckcraft_render::TableCellView],
    text: &[Option<TableText>],
    name: &str,
) -> String {
    let all = cells.iter().map(|c| c.rect).reduce(|a, b| a.union(b)).unwrap_or_default();
    let mut fadings = String::new();
    let mut body = String::new();
    let mut paint = |fill: &Fill, ph: Option<Rgba>, r: deckcraft_geom::Rect, name: String| {
        if let Some((fading, path)) = paint_rect(ctx, fill, ph, (r.x0, r.y0, r.x1, r.y1), &name) {
            fadings.push_str(&fading);
            body.push_str(&path);
        }
    };
    for (i, (fill, ph)) in backgrounds.iter().enumerate() {
        paint(fill, *ph, all, format!("{name}bg{i}"));
    }
    for c in cells {
        if let Some((fill, ph)) = &c.fill {
            paint(fill, *ph, c.rect, format!("{name}r{}c{}", c.row, c.col));
        }
    }
    for c in cells {
        let r = c.rect;
        let sides = [(r.x0, r.y0, r.x0, r.y1), (r.x1, r.y0, r.x1, r.y1), (r.x0, r.y0, r.x1, r.y0), (r.x0, r.y1, r.x1, r.y1)];
        for (b, (ax, ay, bx, by)) in c.borders.iter().zip(sides) {
            if let Some((col, width)) = b {
                let _ = writeln!(
                    body,
                    "\\draw[draw={}, line width={}bp{}] ({},{}) -- ({},{});",
                    color(*col),
                    n(*width),
                    opacity("draw opacity", *col),
                    n(ax),
                    n(ay),
                    n(bx),
                    n(by)
                );
            }
        }
    }
    for (c, t) in cells.iter().zip(text) {
        let Some(t) = t else { continue };
        let [ml, mr, mt, mb] = t.margins;
        let r = c.rect;
        let (anchor, y) = match t.anchor {
            Some(deckcraft_model::text::Anchor::Middle) => ("west", (r.y0 + r.y1) / 2.0),
            Some(deckcraft_model::text::Anchor::Bottom) => ("south west", r.y1 - mb),
            _ => ("north west", r.y0 + mt),
        };
        let _ = writeln!(
            body,
            "\\node[anchor={anchor}, inner sep=0pt, text width={}bp, align=left] at ({},{}) {{%\n{}}};",
            n((r.width() - ml - mr).max(1.0)),
            n(r.x0 + ml),
            n(y),
            t.latex.trim_end()
        );
    }
    let mut out = fadings;
    let _ = writeln!(out, "\\begin{{tikzpicture}}[x=1bp,y=-1bp]");
    let _ = writeln!(out, "\\useasboundingbox ({},{}) rectangle ({},{});", n(all.x0), n(all.y0), n(all.x1), n(all.y1));
    out.push_str(&body);
    out.push_str("\\end{tikzpicture}\n");
    out
}

/// `c` moved a share `k` of the way to grey level `to` (255: white, 0: black).
fn mix(c: Rgba, to: u8, k: f64) -> Rgba {
    let m = |v: u8| (f64::from(v) + (f64::from(to) - f64::from(v)) * k).round().clamp(0.0, 255.0) as u8;
    Rgba::rgba(m(c.r), m(c.g), m(c.b), c.a)
}

/// Text for a pgfplots option value: braces and commas kept inside a group.
fn text(s: &str) -> String {
    format!("{{{}}}", super::texexport::escape(s))
}

/// The chart types drawn as pgfplots or TikZ here; the others are left to a picture.
pub(super) fn chart_supported(kind: ChartType) -> bool {
    use ChartType::*;
    matches!(
        kind,
        Column
            | StackedColumn
            | PercentColumn
            | Bar
            | StackedBar
            | PercentBar
            | Line
            | LineMarkers
            | StackedLine
            | Area
            | StackedArea
            | Scatter
            | Pie
            | Doughnut
    )
}

/// How an axis chart lays out: its orientation, stacking, size and categories.
struct Layout {
    horizontal: bool,
    stacked: bool,
    percent: bool,
    bars: bool,
    size: f64,
    ncat: usize,
}

/// A chart as a pgfplots axis (or a TikZ pie) `w`×`h` points, or `None` for a type drawn as a
/// picture instead.
pub(super) fn chart(ctx: &Ctx, c: &Chart, w: f64, h: f64) -> Option<String> {
    use ChartType::*;
    if !chart_supported(c.kind) || c.series.is_empty() {
        return None;
    }
    if matches!(c.kind, Pie | Doughnut) {
        return Some(pie(ctx, c, w, h));
    }
    let k = Layout {
        horizontal: matches!(c.kind, Bar | StackedBar | PercentBar),
        stacked: matches!(c.kind, StackedColumn | StackedBar | PercentColumn | PercentBar | StackedLine | StackedArea),
        percent: matches!(c.kind, PercentColumn | PercentBar),
        bars: matches!(c.kind, Column | StackedColumn | PercentColumn | Bar | StackedBar | PercentBar),
        size: c.text_size.unwrap_or_else(|| (h.min(w) / 22.0).clamp(7.0, 18.0)),
        ncat: c.categories.len().max(c.series.iter().map(|s| s.values.len()).max().unwrap_or(0)),
    };
    // Horizontal bars side by side: pgfplots stacks the first series lowest; the slide shows it on top.
    let reversed = k.horizontal && !k.stacked;
    let order: Vec<usize> = if reversed { (0..c.series.len()).rev().collect() } else { (0..c.series.len()).collect() };
    let mut opts = axis_options(c, &k, w, h);
    if reversed {
        opts.push("reverse legend".to_owned());
    }
    let mut out = String::new();
    let _ = writeln!(out, "\\begin{{tikzpicture}}\n\\begin{{axis}}[\n  {}\n]", opts.join(",\n  "));
    for si in order {
        out.push_str(&series_plot(ctx, c, &k, si));
    }
    if c.legend.is_some() {
        let names: Vec<String> = c.series.iter().map(|s| text(&s.name)).collect();
        let _ = writeln!(out, "\\legend{{{}}}", names.join(","));
    }
    out.push_str("\\end{axis}\n\\end{tikzpicture}\n");
    Some(out)
}

/// The axis's options: size, fonts, DeckCraft's look, categories, stacking, titles, legend.
fn axis_options(c: &Chart, k: &Layout, w: f64, h: f64) -> Vec<String> {
    let size = k.size;
    let font = |s: f64| format!("font=\\fontsize{{{}}}{{{}}}\\selectfont", n(s), n(s * 1.2));
    let mut opts: Vec<String> = vec![
        format!("width={}bp", n(w)),
        format!("height={}bp", n(h)),
        format!("tick label style={{{}}}", font(size)),
        format!("label style={{{}}}", font(size)),
        format!("legend style={{{}, draw=none}}", font(size)),
        // As DeckCraft draws charts: light grid lines, a value axis without its line, no frame.
        "axis lines*=left".to_owned(),
        "axis line style={draw=gray!60}".to_owned(),
        "major grid style={line width=0.4pt, draw=gray!25}".to_owned(),
        "tick style={draw=none}".to_owned(),
        "title style={text=gray!80!black}".to_owned(),
    ];
    if let Some(t) = c.title.as_deref().filter(|t| !t.trim().is_empty()) {
        opts.push(format!("title={}, title style={{{}}}", text(t), font(c.title_size.unwrap_or(size * 1.4))));
    }
    let (category_axis, value_axis) = if k.horizontal { ("y", "x") } else { ("x", "y") };
    if c.kind != ChartType::Scatter {
        let ticks: Vec<String> = (0..k.ncat).map(|i| i.to_string()).collect();
        let labels: Vec<String> = (0..k.ncat).map(|i| text(c.categories.get(i).map_or("", String::as_str))).collect();
        opts.push(format!("{category_axis}tick={{{}}}", ticks.join(",")));
        opts.push(format!("{category_axis}ticklabels={{{}}}", labels.join(",")));
        opts.push(format!("enlarge {category_axis} limits={}", if k.bars { "0.15" } else { "0.05" }));
    }
    if k.bars {
        let style = if k.horizontal { "xbar" } else { "ybar" };
        opts.push(if k.stacked { format!("{style} stacked") } else { style.to_owned() });
        let room = if k.horizontal { h } else { w } / (k.ncat.max(1) as f64);
        let per = if k.stacked { 1.0 } else { c.series.len().max(1) as f64 };
        opts.push(format!("bar width={}bp", n((room * 0.6 / per).max(1.0))));
    } else if k.stacked {
        opts.push("stack plots=y".to_owned());
    }
    if c.gridlines {
        opts.push(format!("{value_axis}majorgrids"));
    }
    if let Some(t) = c.axis_titles.0.as_deref().filter(|t| !t.is_empty()) {
        opts.push(format!("{category_axis}label={}", text(t)));
    }
    if let Some(t) = c.axis_titles.1.as_deref().filter(|t| !t.is_empty()) {
        opts.push(format!("{value_axis}label={}", text(t)));
    }
    if k.percent {
        opts.push(format!("{value_axis}max=100"));
        opts.push(format!("{value_axis}ticklabel={{\\pgfmathprintnumber{{\\tick}}\\%}}"));
    }
    // Values that are all positive start from zero, as the slide shows them.
    if c.kind != ChartType::Scatter && c.series.iter().flat_map(|s| s.values.iter().flatten()).all(|v| *v >= 0.0) {
        opts.push(format!("{value_axis}min=0"));
    }
    opts.push(format!("{value_axis} axis line style={{draw=none}}"));
    if c.data_labels {
        opts.push("nodes near coords".to_owned());
    }
    match c.legend.as_deref() {
        Some("b") => opts.push("legend style={at={(0.5,-0.12)}, anchor=north, legend columns=-1}".to_owned()),
        Some("t") => opts.push("legend style={at={(0.5,1.02)}, anchor=south, legend columns=-1}".to_owned()),
        Some("l") => opts.push("legend pos=outer north west".to_owned()),
        Some(_) => opts.push("legend pos=outer north east".to_owned()),
        None => {}
    }
    opts
}

/// One series as an `\\addplot`: bars, an area or a line, in the colours the slide shows.
fn series_plot(ctx: &Ctx, c: &Chart, k: &Layout, si: usize) -> String {
    use ChartType::*;
    let s = &c.series[si];
    let fill = deckcraft_render::series_fill(ctx, c, si, Some(s));
    let line = deckcraft_render::series_line(ctx, c, si, s);
    let area = matches!(c.kind, Area | StackedArea);
    let style = if k.bars {
        format!("fill={}, draw=none, area legend", color(fill))
    } else if area {
        format!("fill={}, draw={}, fill opacity=0.8, area legend", color(fill), color(line))
    } else {
        let marks =
            if c.kind == LineMarkers || s.marker.as_deref().is_some_and(|m| m != "none") || c.kind == Scatter { "mark=*" } else { "mark=none" };
        let only = if c.kind == Scatter && s.line.as_ref().is_none_or(|l| l.fill.is_none()) { ", only marks" } else { "" };
        let smooth = if s.smooth { ", smooth" } else { "" };
        format!("draw={}, line width=1.5bp, {marks}, mark options={{fill={}}}{smooth}{only}", color(line), color(line))
    };
    // Percent charts: each category's values as shares of its total.
    let total = |i: usize| c.series.iter().filter_map(|s| s.values.get(i).copied().flatten()).map(f64::abs).sum::<f64>();
    let mut coords = String::new();
    for i in 0..k.ncat.max(s.values.len()) {
        let Some(v) = s.values.get(i).copied().flatten() else { continue };
        let v = if k.percent && total(i) > 0.0 { 100.0 * v / total(i) } else { v };
        let x = if c.kind == Scatter { s.x_values.get(i).copied().flatten().unwrap_or(i as f64 + 1.0) } else { i as f64 };
        let (a, b) = if k.horizontal { (v, x) } else { (x, v) };
        let _ = write!(coords, " ({},{})", n(a), n(b));
    }
    let close = if area { " \\closedcycle" } else { "" };
    format!("\\addplot[{style}] coordinates {{{coords} }}{close};\n")
}

/// A pie (or doughnut) of the first series, slices clockwise from the top as PowerPoint draws
/// them, with a legend of the categories when the chart has one.
fn pie(ctx: &Ctx, c: &Chart, w: f64, h: f64) -> String {
    let s = &c.series[0];
    let values: Vec<f64> = s.values.iter().map(|v| v.unwrap_or(0.0).max(0.0)).collect();
    let total: f64 = values.iter().sum();
    let size = c.text_size.unwrap_or_else(|| (h.min(w) / 22.0).clamp(7.0, 18.0));
    let legend = c.legend.is_some();
    // The legend in a row under the pie (top or bottom), or a column at its right.
    let row = matches!(c.legend.as_deref(), Some("b" | "t"));
    let title_h = if c.title.as_deref().is_some_and(|t| !t.trim().is_empty()) { c.title_size.unwrap_or(size * 1.4) * 1.8 } else { 0.0 };
    let legend_h = if row { size * 2.5 } else { 0.0 };
    let room_h = (h - title_h - legend_h).max(1.0);
    let room_w = if legend && !row { w * 0.65 } else { w };
    let r = room_w.min(room_h) * 0.45;
    let (cx, cy) = (if legend && !row { w * 0.35 } else { w / 2.0 }, title_h + room_h / 2.0);
    let mut out = String::new();
    let _ = writeln!(out, "\\begin{{tikzpicture}}[x=1bp,y=-1bp]");
    let _ = writeln!(out, "\\useasboundingbox (0,0) rectangle ({},{});", n(w), n(h));
    if let Some(t) = c.title.as_deref().filter(|t| !t.trim().is_empty()) {
        let ts = c.title_size.unwrap_or(size * 1.4);
        let _ = writeln!(
            out,
            "\\node[anchor=north, text=gray!80!black, font=\\fontsize{{{}}}{{{}}}\\selectfont] at ({},0) {{{}}};",
            n(ts),
            n(ts * 1.2),
            n(w / 2.0),
            super::texexport::escape(t)
        );
    }
    // TikZ angles count anticlockwise on the page; with y down they turn clockwise: start at the top.
    let mut a = -90.0;
    for (i, v) in values.iter().enumerate() {
        if total <= 0.0 || *v <= 0.0 {
            continue;
        }
        let sweep = 360.0 * v / total;
        let col = deckcraft_render::pie_slice_color(ctx, c, Some(s), i);
        let _ = writeln!(
            out,
            "\\fill[fill={}, draw=white, line width=1bp] ({},{}) -- ++({}:{}) arc[start angle={}, end angle={}, radius={}] -- cycle;",
            color(col),
            n(cx),
            n(cy),
            n(a),
            n(r),
            n(a),
            n(a + sweep),
            n(r)
        );
        a += sweep;
    }
    if c.kind == ChartType::Doughnut {
        // The hole as a share of the radius (stored 0–1, or a percentage).
        let hole = if c.hole_size > 1.0 { c.hole_size / 100.0 } else { c.hole_size };
        let _ = writeln!(out, "\\fill[white] ({},{}) circle[radius={}];", n(cx), n(cy), n(r * hole.clamp(0.1, 0.9)));
    }
    if legend && row {
        // Keys side by side, centred under the pie.
        let widths: Vec<f64> = c.categories.iter().map(|name| size * 2.2 + name.chars().count() as f64 * size * 0.55).collect();
        let mut lx = (w - widths.iter().sum::<f64>()) / 2.0;
        let y = h - legend_h / 2.0 - size / 2.0;
        for (i, name) in c.categories.iter().enumerate() {
            let col = deckcraft_render::pie_slice_color(ctx, c, Some(s), i);
            let _ = writeln!(
                out,
                "\\fill[fill={}] ({},{}) rectangle ++({},{}); \\node[anchor=west, font=\\fontsize{{{}}}{{{}}}\\selectfont] at ({},{}) {{{}}};",
                color(col),
                n(lx),
                n(y),
                n(size * 0.8),
                n(size * 0.8),
                n(size),
                n(size * 1.2),
                n(lx + size),
                n(y + size * 0.4),
                super::texexport::escape(name)
            );
            lx += widths[i];
        }
    } else if legend {
        for (i, name) in c.categories.iter().enumerate() {
            let col = deckcraft_render::pie_slice_color(ctx, c, Some(s), i);
            let y = cy - (c.categories.len() as f64 * size * 1.5) / 2.0 + i as f64 * size * 1.5;
            let lx = w * 0.72;
            let _ = writeln!(
                out,
                "\\fill[fill={}] ({},{}) rectangle ++({},{}); \\node[anchor=west, font=\\fontsize{{{}}}{{{}}}\\selectfont] at ({},{}) {{{}}};",
                color(col),
                n(lx),
                n(y),
                n(size),
                n(size),
                n(size),
                n(size * 1.2),
                n(lx + size * 1.5),
                n(y + size / 2.0),
                super::texexport::escape(name)
            );
        }
    }
    out.push_str("\\end{tikzpicture}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::{BezPath, path_tikz};

    #[test]
    fn a_star_and_a_chart_become_tikz_and_pgfplots() {
        use serde_json::json;
        let mut s = crate::Session::with_new();
        s.execute("shape.insert", &json!({"preset": "star5", "rect": [40, 40, 120, 110]})).unwrap();
        s.execute("shape.line", &json!({"width": 2, "dash": "dash", "tail": "triangle"})).unwrap();
        s.execute("slide.new", &json!({})).unwrap();
        s.execute("insert.chart", &json!({"type": "stackedColumn"})).unwrap();
        let tex = crate::cmd::texexport::beamer(&s.doc().unwrap().doc, "deck").tex;
        assert!(tex.contains("\\usepackage{tikz}") && tex.contains("\\usepackage{pgfplots}"));
        let star = tex.lines().find(|l| l.starts_with("\\path[")).expect("the star's outline");
        assert!(star.contains("fill=") && star.contains("dash pattern=") && star.contains("-- cycle"));
        assert!(tex.contains("ybar stacked") && tex.contains("\\addplot["), "the chart as pgfplots");
    }

    #[test]
    fn paths_become_tikz_with_their_curves_and_closes() {
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.line_to((10.0, 0.0));
        p.quad_to((10.0, 10.0), (0.0, 10.0));
        p.close_path();
        let t = path_tikz(&p);
        assert!(t.starts_with(" (0,0) -- (10,0)"));
        assert!(t.contains(".. controls") && t.ends_with("-- cycle"));
    }
}
