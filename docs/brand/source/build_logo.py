# /// script
# dependencies = ["fonttools"]
# ///
"""Builds the sdich logo files. Run: uv run docs/brand/source/build_logo.py

The lettering is Baloo 2 ExtraBold, written as outlines. The blossom is the dot below of "ị".
"""

import math
import pathlib
import xml.etree.ElementTree

from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

HERE = pathlib.Path(__file__).resolve().parent
BRAND, ASSETS = HERE.parent, HERE.parents[2] / "assets"
INK, GOLD, CREAM = "#16182B", "#F6B81A", "#FFF6E0"

FONT = instantiateVariableFont(TTFont(HERE / "fonts/Baloo2.ttf"), {"wght": 800})
GLYPHS, CMAP = FONT.getGlyphSet(), FONT.getBestCmap()


def num(value):
    return f"{value:.2f}".rstrip("0").rstrip(".")


def bounds(letter):
    pen = BoundsPen(GLYPHS)
    GLYPHS[CMAP[ord(letter)]].draw(pen)
    return pen.bounds


def outline(letter, x, y, scale=1.0):
    """The letter with the left edge of its ink at x and its baseline at y."""
    pen = SVGPathPen(GLYPHS, ntos=num)
    left = bounds(letter)[0] * scale
    GLYPHS[CMAP[ord(letter)]].draw(TransformPen(pen, (scale, 0, 0, -scale, x - left, y)))
    return pen.getCommands()


def blossom(cx, cy, radius):
    """One mirror-symmetric petal turned in exact steps of 72 degrees, and a solid centre."""
    petal = [(0, 0), (-0.50, -0.36), (-0.54, -1), (0, -1), (0.54, -1), (0.50, -0.36), (0, 0)]
    path = ""
    for step in range(5):
        sin, cos = math.sin(math.radians(72 * step)), math.cos(math.radians(72 * step))
        p = [f"{num(cx + radius * (x * cos - y * sin))} {num(cy + radius * (x * sin + y * cos))}" for x, y in petal]
        path += f"M{p[0]}C{p[1]} {p[2]} {p[3]}C{p[4]} {p[5]} {p[6]}Z"
    r = radius * 0.3
    return path + f"M{num(cx - r)} {num(cy)}a{num(r)} {num(r)} 0 1 1 {num(2 * r)} 0a{num(r)} {num(r)} 0 1 1 {num(-2 * r)} 0Z"


def write(path, title, box, body):
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}">\n  <title>{title}</title>\n  {body}\n</svg>\n'
    xml.etree.ElementTree.fromstring(svg)
    path.write_text(svg)


def wordmark(ink):
    x, letters, gap = 0, "", 46
    for letter in "sdich":
        left, _, right, _ = bounds(letter)
        letters += outline(letter, x, 0)
        if letter == "i":
            middle, stem = x + (right - left) / 2, right - left
        x += right - left + gap
    radius = stem * 0.80
    top, bottom, pad = max(bounds(letter)[3] for letter in "sdich"), 56 + 1.81 * radius, 40
    box = f"{-pad} {num(-top - pad)} {num(x - gap + 2 * pad)} {num(top + bottom + 2 * pad)}"
    return box, f'<path fill="{ink}" d="{letters}"/>\n  <path fill="{GOLD}" d="{blossom(middle, 56 + radius, radius)}"/>'


def icon(height, radius, gap, corner):
    left, low, right, high = bounds("s")
    scale = height / (high - low)
    top = (1024 - height - gap - 1.81 * radius) / 2
    letter = outline("s", 512 - (right - left) * scale / 2, top + height + low * scale, scale)
    return (
        f'<rect width="1024" height="1024" rx="{corner}" fill="{INK}"/>\n  <path fill="{CREAM}" d="{letter}"/>\n'
        f'  <path fill="{GOLD}" d="{blossom(512, top + height + gap + radius, radius)}"/>'
    )


TITLE = "sdich: the letter s over an apricot blossom"
write(ASSETS / "sdich.svg", TITLE, "0 0 1024 1024", icon(440, 148, 52, 232))
write(ASSETS / "sdich-small.svg", TITLE, "0 0 1024 1024", icon(500, 176, 56, 200))
for name, ink in (("wordmark", INK), ("wordmark-dark", CREAM)):
    write(BRAND / f"{name}.svg", "sdịch, with an apricot blossom as the dot below", *wordmark(ink))
