# /// script
# dependencies = ["numpy", "pillow", "potracer"]
# ///
"""Builds the sdich logo files. Run: uv run docs/brand/source/build_logo.py

`wordmark.webp` and `icon.webp` in this folder are the approved artwork. The letters are traced to
outlines, and the blossom is drawn again from circles that are fitted to the picture. Needs
`rsvg-convert` and `magick` for the Windows icon.
"""

import math
import pathlib
import subprocess
import tempfile
import xml.etree.ElementTree

import numpy as np
import potrace
from PIL import Image, ImageFilter

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BRAND, ASSETS = HERE.parent, ROOT / "assets"
INK, GOLD, CREAM = "#16182B", "#F6B81A", "#FFF6E0"
ICO_SIZES = (16, 20, 24, 32, 40, 48, 64, 256)


def pixels(name):
    return np.array(Image.open(HERE / name).convert("RGB")).astype(float)


def near(picture, colour, distance):
    return np.linalg.norm(picture - colour, axis=-1) < distance


def coverage(picture, background, ink):
    """How much of each pixel is ink, from 0 to 1."""
    axis = np.subtract(ink, background).astype(float)
    return np.clip((picture - background) @ axis / (axis @ axis), 0, 1)


def region(colour):
    """Where one colour is drawn, with its soft edge. Thin fringes of that colour do not count."""
    solid = Image.fromarray(colour).filter(ImageFilter.MinFilter(7))
    return np.array(solid.filter(ImageFilter.MaxFilter(19)))


def box(mask):
    ys, xs = np.nonzero(mask)
    return xs.min(), ys.min(), xs.max() + 1, ys.max() + 1


def num(value):
    return f"{value:.1f}".rstrip("0").rstrip(".")


def outline(alpha, move):
    """The shapes of a coverage mask as path data. `move` is (scale, x, y) from picture pixels."""
    scale, dx, dy = move
    left, top, right, bottom = box(alpha > 0.5)
    left, top = left - 4, top - 4
    part = Image.fromarray((alpha[top : bottom + 4, left : right + 4] * 255).astype(np.uint8))
    part = part.resize((part.width * 2, part.height * 2), Image.BICUBIC).filter(ImageFilter.GaussianBlur(1.8))
    # potracer traces the pixels that are False.
    curves = potrace.Bitmap(np.array(part) <= 127).trace(turdsize=24, opttolerance=0.5)

    def at(point):
        return f"{num(scale * (left + point.x / 2) + dx)} {num(scale * (top + point.y / 2) + dy)}"

    path = ""
    for curve in curves:
        path += f"M{at(curve.start_point)}"
        for part in curve.segments:
            if part.is_corner:
                path += f"L{at(part.c)} {at(part.end_point)}"
            else:
                path += f"C{at(part.c1)} {at(part.c2)} {at(part.end_point)}"
        path += "Z"
    return path


def blossom(alpha, move):
    """The flower of a coverage mask as five equal circles around a round hole, as path data."""
    solid = alpha > 0.5
    left, top, right, bottom = box(solid)
    width = right - left
    cx, cy = (left + right) / 2, top + 0.53 * (bottom - top)
    ys, xs = np.nonzero(~solid[top:bottom, left:right])
    for _ in range(3):  # the centre of the hole
        near_centre = np.hypot(xs + left - cx, ys + top - cy) < 0.2 * width
        cx, cy = xs[near_centre].mean() + left + 0.5, ys[near_centre].mean() + top + 0.5

    def edge(degrees, radii):
        """The first radius along a ray that is inside the flower."""
        angle = math.radians(degrees)
        x, y = cx + radii * math.cos(angle) - 0.5, cy + radii * math.sin(angle) - 0.5
        return radii[solid[y.round().astype(int), x.round().astype(int)].argmax()]

    inward, outward = np.arange(0.6 * width, 0, -0.25), np.arange(0, 0.3 * width, 0.25)
    tip = np.mean([edge(-90 + 72 * k, inward) for k in range(5)])
    notch = np.mean([edge(-54 + 72 * k, inward) for k in range(5)])
    hole = np.mean([edge(degrees, outward) for degrees in range(0, 360, 10)])

    def notch_of(distance):
        """Where two neighbouring circles meet, for circles `distance` from the centre."""
        root = (tip - distance) ** 2 - (distance * math.sin(math.radians(36))) ** 2
        return distance * math.cos(math.radians(36)) + math.sqrt(max(root, 0))

    # The farther out the circles sit, the smaller they are and the deeper the notches.
    low, high = 0.0, tip / (1 + math.sin(math.radians(36)))
    for _ in range(40):
        distance = (low + high) / 2
        low, high = (distance, high) if notch_of(distance) > notch else (low, distance)
    radius, meet = tip - distance, notch_of(distance)
    half_arc = math.atan2(meet * math.sin(math.radians(36)), meet * math.cos(math.radians(36)) - distance)

    scale, dx, dy = move
    cx, cy = scale * cx + dx, scale * cy + dy

    def corner(k):
        angle = math.radians(-54 + 72 * k)
        return f"{num(cx + scale * meet * math.cos(angle))} {num(cy + scale * meet * math.sin(angle))}"

    r, h = num(scale * radius), num(scale * hole)
    petals = "".join(f"A{r} {r} 0 {int(half_arc > math.pi / 2)} 1 {corner(k)}" for k in range(5))
    hole_path = (
        f"M{num(cx - scale * hole)} {num(cy)}a{h} {h} 0 1 0 {num(2 * scale * hole)} 0"
        f"a{h} {h} 0 1 0 {num(-2 * scale * hole)} 0Z"
    )
    return f"M{corner(-1)}{petals}Z{hole_path}"


def write(path, title, view, body):
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}">\n  <title>{title}</title>\n  {body}\n</svg>\n'
    xml.etree.ElementTree.fromstring(svg)
    path.write_text(svg)


def wordmark():
    picture = pixels("wordmark.webp")
    white, ink, gold = (255, 255, 255), (12, 18, 48), (246, 187, 18)
    flower = region(near(picture, gold, 20))
    letters = coverage(picture, white, ink) * ~flower
    flower_mask = coverage(picture, white, gold) * flower
    left, top, right, bottom = box((letters > 0.5) | (flower_mask > 0.5))
    pad = 24
    view = f"0 0 {right - left + 2 * pad} {bottom - top + 2 * pad}"
    move = (1, pad - left, pad - top)
    return view, outline(letters, move), blossom(flower_mask, move)


def icon():
    """Returns the traced letter and blossom and where the tile puts them, in a 1024 square."""
    picture = pixels("icon.webp")
    navy, cream, gold = (22, 24, 43), (255, 246, 224), (246, 184, 26)
    left, top, right, _ = box(near(picture, navy, 20))
    size = right - left
    inside = np.zeros(picture.shape[:2], bool)
    inset = size // 11
    inside[top + inset : top + size - inset, left + inset : left + size - inset] = True
    flower = region(near(picture, gold, 20) & inside)
    letter = coverage(picture, navy, cream) * (inside & ~flower)
    flower_mask = coverage(picture, navy, gold) * flower
    scale = 1024 / size
    return letter, flower_mask, (scale, -scale * left, -scale * top)


def tile_svg(letter, flower, move):
    return (
        f'<rect width="1024" height="1024" rx="224" fill="{INK}"/>\n'
        f'  <path fill="{CREAM}" fill-rule="evenodd" d="{outline(letter, move)}"/>\n'
        f'  <path fill="{GOLD}" fill-rule="evenodd" d="{blossom(flower, move)}"/>'
    )


def windows_icon():
    with tempfile.TemporaryDirectory() as folder:
        frames = [f"{folder}/{size}.png" for size in ICO_SIZES]
        for size, frame in zip(ICO_SIZES, frames):
            command = ["rsvg-convert", "-w", str(size), "-h", str(size), ASSETS / "sdich-small.svg", "-o", frame]
            subprocess.run(command, check=True)
        subprocess.run(["magick", *frames, ROOT / "crates/app/windows/sdich.ico"], check=True)


def main():
    title = "sdich: the letter s beside an apricot blossom"
    letter, flower, tile = icon()
    write(ASSETS / "sdich.svg", title, "0 0 1024 1024", tile_svg(letter, flower, tile))

    # Small sizes: the same pair, centred and 12 % larger.
    left, top, right, bottom = box((letter > 0.5) | (flower > 0.5))
    scale = tile[0] * 1.12
    larger = (scale, 512 - scale * (left + right) / 2, 512 - scale * (top + bottom) / 2)
    write(ASSETS / "sdich-small.svg", title, "0 0 1024 1024", tile_svg(letter, flower, larger))

    view, letters, petals = wordmark()
    for name, ink in (("wordmark", INK), ("wordmark-dark", CREAM)):
        body = (
            f'<path fill="{ink}" fill-rule="evenodd" d="{letters}"/>\n'
            f'  <path fill="{GOLD}" fill-rule="evenodd" d="{petals}"/>'
        )
        write(BRAND / f"{name}.svg", "sdịch, with an apricot blossom as the dot below", view, body)

    windows_icon()


if __name__ == "__main__":
    main()
