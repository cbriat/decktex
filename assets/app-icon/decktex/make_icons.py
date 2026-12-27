"""DeckTeX's app icons: slides and presentations with the LaTeX logo.

    python3 make_icons.py "$(kpsewhich lmroman10-regular.otf)" .

writes deck.svg (the default icon), screen.svg, slide.svg and play.svg here. The logo's letters are
Latin Modern Roman outlines (GUST Font License), placed as LaTeX's \\LaTeX command places them: a
small raised A, a lowered E, and the kerns between them. render.sh turns the SVGs into the PNG,
ICNS and ICO files the app and its packages use.
"""
import sys
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

FONT = sys.argv[1]
OUT = sys.argv[2]
font = TTFont(FONT)
gs = font.getGlyphSet()
cmap = font.getBestCmap()
UPM = font["head"].unitsPerEm
CAP = 683.0  # Latin Modern cap height (units)
EX = 431.0   # x-height (units)


def glyph_path(ch, x, y, scale):
    """SVG path of `ch` with its origin at (x, y) (y down), `scale` px per unit."""
    name = cmap[ord(ch)]
    pen = SVGPathPen(gs)
    gs[name].draw(TransformPen(pen, (scale, 0, 0, -scale, x, y)))
    return pen.getCommands(), gs[name].width * scale


def latex_logo(cx, baseline, size, fill):
    """The LaTeX logo centred at cx, its baseline at `baseline`, `size` px per em."""
    s = size / UPM
    em = size
    parts = []
    # (char, scale factor, raise in units, kern before in em)
    seq = [("L", 1.0, 0, 0.0), ("A", 0.72, CAP * (1 - 0.72), -0.36), ("T", 1.0, 0, -0.15),
           ("E", 1.0, -EX / 2, -0.1667), ("X", 1.0, 0, -0.125)]
    # measure
    x = 0.0
    placed = []
    for ch, k, rise, kern in seq:
        x += kern * em
        w = gs[cmap[ord(ch)]].width * s * k
        placed.append((ch, k, rise, x))
        x += w
    total = x
    x0 = cx - total / 2
    for ch, k, rise, x in placed:
        d, _ = glyph_path(ch, x0 + x, baseline - rise * s, s * k)
        parts.append(d)
    return f'<path fill="{fill}" d="{" ".join(parts)}"/>'


def tile(fill, extra=""):
    # macOS-style tile: 824 px square in a 1024 canvas, corner radius 185.
    return f'<rect x="100" y="100" width="824" height="824" rx="185" fill="{fill}"{extra}/>'


def svg(body, defs=""):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024"><defs>{defs}</defs>{body}</svg>'


BLUE = "#2E3192"      # a deep beamer-like blue
NAVY = "#1B1F4B"
CREAM = "#F7F4EA"
ORANGE = "#F26B1D"
TEAL = "#0F766E"
grad = lambda gid, a, b: f'<linearGradient id="{gid}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient>'
shadow = '<filter id="sh" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="0" dy="10" stdDeviation="14" flood-color="#000" flood-opacity="0.28"/></filter>'

designs = {}

# A. A projection screen on its stand (DeckCraft's family of shapes), the LaTeX logo on it.
designs["screen"] = svg(
    tile("url(#g)")
    + '<rect x="196" y="230" width="632" height="440" rx="26" fill="#FFFFFF" stroke="#0E1033" stroke-width="22"/>'
    + '<rect x="250" y="292" width="300" height="26" rx="13" fill="#0E1033" opacity="0.85"/>'
    + latex_logo(512, 540, 190, BLUE)
    + '<rect x="501" y="670" width="22" height="120" fill="#0E1033"/><rect x="400" y="782" width="224" height="22" rx="11" fill="#0E1033"/>',
    grad("g", "#3B40B5", "#23267A"),
)

# B. A beamer slide: a blue title bar, the logo, and three items; on a dark tile.
designs["slide"] = svg(
    tile("url(#g)")
    + '<g filter="url(#sh)"><rect x="160" y="260" width="704" height="504" rx="30" fill="#FFFFFF"/></g>'
    + '<path d="M160 290 a30 30 0 0 1 30 -30 h644 a30 30 0 0 1 30 30 v82 h-704 z" fill="#3B40B5"/>'
    + '<rect x="206" y="300" width="250" height="30" rx="15" fill="#FFFFFF" opacity="0.9"/>'
    + latex_logo(512, 560, 200, NAVY)
    + '<g fill="#3B40B5"><polygon points="226,630 252,645 226,660"/><rect x="270" y="636" width="230" height="18" rx="9" opacity="0.55"/>'
    + '<polygon points="226,690 252,705 226,720"/><rect x="270" y="696" width="320" height="18" rx="9" opacity="0.55"/></g>',
    grad("g", "#262A62", "#14173A") + shadow,
)

# C (the default). A deck of slides fanned out, the front one with the logo, on a cream tile with
# a darker edge so it holds on light backgrounds at small sizes.
designs["deck"] = svg(
    '<rect x="107" y="107" width="810" height="810" rx="178" fill="#F7F4EA" stroke="#B9AE8E" stroke-width="14"/>'
    + '<g filter="url(#sh)">'
    + '<rect x="214" y="226" width="640" height="440" rx="30" fill="#F26B1D" transform="rotate(-9 534 446)"/>'
    + '<rect x="194" y="282" width="640" height="440" rx="30" fill="#3B40B5" transform="rotate(-3 514 502)"/>'
    + '<rect x="170" y="338" width="684" height="470" rx="32" fill="#FFFFFF"/></g>'
    + latex_logo(512, 640, 236, NAVY)
    + '<polygon points="770,724 816,751 770,778" fill="#F26B1D"/>',
    shadow,
)

# D. Minimal: the logo in white on blue, a play triangle for the slide show.
designs["play"] = svg(
    tile("url(#g)")
    + latex_logo(512, 560, 260, "#FFFFFF")
    + '<g transform="translate(512 720)"><circle r="78" fill="#F26B1D"/><polygon points="-24,-38 42,0 -24,38" fill="#FFFFFF"/></g>',
    grad("g", "#3B40B5", "#1F2270"),
)

for name, body in designs.items():
    with open(f"{OUT}/{name}.svg", "w") as f:
        f.write(body + "\n")
print("\n".join(designs))
