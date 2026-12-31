#!/usr/bin/env python3
"""Draws what all screens have in common (shared/panels/assets), for both editions:

    python3 tools/gen_panels.py [folder with 6x10-ISO8859-1.pcf.gz and 5x7-ISO8859-1.pcf.gz]

Without the folder the letters stay as they are.

The letters are those of the X11 fonts "6x10" and "5x7" (package xfonts-base; "Public domain
font. Share and enjoy."), each as wide as what is drawn of it. The rest is our own.

This is what the game's own chests and forms get, and what all screens share. The screens of a
plugin's own have looks, which `tools/gen_looks.py` draws.
"""

import gzip
import io
import os
import shutil
import sys

from PIL import Image, ImageDraw, PcfFontFile

OUT = os.path.join(os.path.dirname(__file__), "..", "shared", "panels", "assets")
FIRST, LAST = 0x20, 0xFF
CELL = 24  # how tall the cell of a letter is: a font lifts a letter as far as it is tall

INK = "12131a"
BACK, BACK2 = "262833", "2e3140"
EDGE, EDGE2 = "4a4e63", "1a1b24"
GOLD, GOLD2 = "e0b04a", "8a6424"
# A card: its edge above and left, its face, and its edge below and right.
KINDS = {
    "grey": ("5a5f76", "3b3f50", "23252f"),
    "red": ("b05a52", "5c3232", "331b1d"),
    "green": ("5f9a55", "33502f", "1c2d1b"),
    "blue": ("5583b8", "2f4766", "1a283c"),
    "gold": ("e0b04a", "6b5228", "3a2c16"),
    "dark": ("353846", "2a2c38", "20222b"),
}

BARS = {"r": "e6786e", "g": "82d278", "b": "78b4f0", "y": "f6c944"}


def rgb(c, a=255):
    return tuple(bytes.fromhex(c)) + (a,)


def new(w, h):
    return Image.new("RGBA", (w, h))


def box(d, x, y, w, h, kind):
    """A raised box with its corners cut."""
    light, face, dark = KINDS[kind]
    d.rectangle((x, y, x + w - 1, y + h - 1), rgb(INK))
    d.rectangle((x + 1, y + 1, x + w - 2, y + h - 2), rgb(face))
    d.line((x + 1, y + 1, x + w - 2, y + 1), rgb(light))
    d.line((x + 1, y + 1, x + 1, y + h - 2), rgb(light))
    d.line((x + 1, y + h - 2, x + w - 2, y + h - 2), rgb(dark))
    d.line((x + w - 2, y + 2, x + w - 2, y + h - 2), rgb(dark))


def sunk(d, x, y, w, h):
    d.rectangle((x, y, x + w - 1, y + h - 1), rgb("1b1c25"))
    d.line((x, y, x + w - 1, y), rgb("0e0f15"))
    d.line((x, y, x, y + h - 1), rgb("0e0f15"))
    d.line((x + 1, y + h - 1, x + w - 1, y + h - 1), rgb("41455a"))
    d.line((x + w - 1, y + 1, x + w - 1, y + h - 1), rgb("41455a"))


def frame(d, x, y, w, h):
    """The panel itself: ink, a line of gold, and its face."""
    d.rectangle((x + 1, y, x + w - 2, y + h - 1), rgb(INK))
    d.rectangle((x, y + 1, x + w - 1, y + h - 2), rgb(INK))
    d.rectangle((x + 1, y + 1, x + w - 2, y + h - 2), rgb(GOLD))
    d.line((x + 1, y + h - 2, x + w - 2, y + h - 2), rgb(GOLD2))
    d.line((x + w - 2, y + 2, x + w - 2, y + h - 2), rgb(GOLD2))
    d.rectangle((x + 2, y + 2, x + w - 3, y + h - 3), rgb(INK))
    d.rectangle((x + 3, y + 3, x + w - 4, y + h - 4), rgb(BACK))


# ----- Java -----

LEFT, TOP = 4, 9  # how far the panel goes over the chest screen's edges (176 by 222)


def java_chest(rows):
    """A chest screen with so many rows: the same frame, with a place for every item."""
    less = 18 * (6 - rows)
    w, h = 176 + 2 * LEFT, 222 + TOP + 5 - less
    p = new(256, 256)
    d = ImageDraw.Draw(p)
    frame(d, 0, 0, w, h)
    d.rectangle((3, 3, w - 4, TOP + 4), rgb(BACK2))
    d.line((3, TOP + 5, w - 4, TOP + 5), rgb(EDGE2))
    at = lambda x, y: (x + LEFT, y + TOP)
    _, y = at(0, 126 - less)
    d.line((3, y + 1, w - 4, y + 1), rgb(EDGE2))
    d.line((3, y + 2, w - 4, y + 2), rgb(EDGE))
    for r in range(rows + 4):
        for c in range(9):
            y = 17 + 18 * r if r < rows else 138 - less + 18 * (r - rows) + (4 if r == rows + 3 else 0)
            sunk(d, *at(7 + 18 * c, y), 18, 18)
    return p


def java_dialog():
    """What is behind the words of a dialog: its title, a button (the game's own has a white edge
    around it when the pointer is on it), and the two halves of a line of text, three times."""
    banner = new(240, 20)
    d = ImageDraw.Draw(banner)
    frame(d, 0, 0, 240, 20)
    key = new(148, 18)
    box(ImageDraw.Draw(key), 0, 0, 148, 18, "grey")
    sheet = new(290, 27)
    d = ImageDraw.Draw(sheet)
    frame(d, 0, 0, 290, 27)
    return {"banner": banner, "key": key, "sheet": sheet}


# ----- Bedrock -----


def bedrock_pictures():
    """Boxes and the frame are stretched from the middle, so they are small."""
    pictures = {}
    for k in ("grey", "gold"):
        p = new(8, 8)
        box(ImageDraw.Draw(p), 0, 0, 8, 8, k)
        pictures["box_" + k.ljust(8, "_")] = p
    p = new(4, 4)
    ImageDraw.Draw(p).rectangle((0, 0, 3, 3), rgb("ffffff"))
    pictures["white"] = p
    # What is around the button that is pointed at: white between two dark lines.
    p = new(12, 12)
    d = ImageDraw.Draw(p)
    for n, c in enumerate(("000000", "ffffff", "ffffff", "000000")):
        d.rectangle((n, n, 11 - n, 11 - n), outline=rgb(c))
    pictures["pointed"] = p
    # A form: the frame with a line for its title. Chests: the same without the line.
    p = new(24, 40)
    d = ImageDraw.Draw(p)
    frame(d, 0, 0, 24, 40)
    d.rectangle((3, 3, 20, 19), rgb(BACK2))
    d.line((3, 20, 20, 20), rgb(EDGE2))
    sunk(d, 6, 22, 12, 12)
    pictures["dialog"] = p
    p = new(16, 16)
    frame(ImageDraw.Draw(p), 0, 0, 16, 16)
    pictures["box"] = p
    p = new(12, 12)
    d = ImageDraw.Draw(p)
    frame(d, 0, 0, 12, 12)
    d.rectangle((3, 3, 8, 8), rgb(BACK2))
    pictures["header"] = p
    p = new(18, 18)
    sunk(ImageDraw.Draw(p), 0, 0, 18, 18)
    pictures["cell"] = p
    for name, edge in [("sunk", None), ("sunk_on", GOLD)]:
        p = new(8, 8)
        d = ImageDraw.Draw(p)
        sunk(d, 0, 0, 8, 8)
        if edge:
            d.rectangle((0, 0, 7, 7), outline=rgb(edge))
        pictures[name] = p
    for name in ["switch_on", "switch_off", "switch_on_hover", "switch_off_hover"]:
        on, hover = "on" in name.split("_"), name.endswith("hover")
        p = new(30, 16)
        d = ImageDraw.Draw(p)
        sunk(d, 0, 2, 30, 12)
        d.rectangle((2, 4, 27, 11), rgb("33502f" if on else "2a2c38"))
        if hover:
            d.rectangle((0, 2, 29, 13), outline=rgb("ffffff"))
        box(d, 16 if on else 0, 0, 14, 16, "green" if on else "grey")
        pictures[name] = p
    for k, c in BARS.items():
        for n in range(21):
            p = new(40, 3)
            d = ImageDraw.Draw(p)
            d.rectangle((0, 0, 39, 2), rgb("14151c"))
            if n:
                d.rectangle((0, 0, 2 * n - 1, 2), rgb(c))
            pictures[f"bar_{k}{n:02}_"] = p
    return pictures


# ----- letters -----

# Two small letters are hard to tell from others in the X11 font.
CLEARER = {
    "w": ("#...#", "#.#.#", "#.#.#", ".#.#."),
    "m": ("##.#.", "#.#.#", "#.#.#", "#.#.#"),
}


def letters(path, clearer={}):
    font = PcfFontFile.PcfFontFile(io.BytesIO(gzip.open(path).read()), "latin-1")
    sheet, widths = new(16 * 8, (LAST + 1 - FIRST) // 16 * CELL), bytearray()
    # The highest row a letter without an accent uses is the top of the cell.
    top = min(font.glyph[c][1][1] + font.glyph[c][3].convert("L").getbbox()[1] for c in range(0x30, 0x5B) if font.glyph[c][3].convert("L").getbbox())
    for c in range(FIRST, LAST + 1):
        g = font.glyph[c]
        picture = g and g[3].convert("L")
        if chr(c) in clearer:
            rows = clearer[chr(c)]
            foot = g[1][1] + picture.getbbox()[3]
            picture = Image.new("L", (5, 4))
            picture.putdata([255 * (p == "#") for r in rows for p in r])
            g = (g[0], (0, foot - 4, 5, foot), g[2], picture)
        found = picture and picture.getbbox()
        if not found:
            widths.append(0)
            continue
        x0, y0, x1, y1 = found
        widths.append(x1 - x0)
        n = c - FIRST
        down = max(g[1][1] + y0 - top + 2, 0)  # two rows for accents
        sheet.paste((255, 255, 255, 255), (n % 16 * 8, n // 16 * CELL + down), picture.crop(found))
    return sheet, widths


def save(p, *name):
    path = os.path.join(OUT, *name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    p.save(path)


if __name__ == "__main__":
    for rows in range(1, 7):
        save(java_chest(rows), "java", f"chest{rows}.png")
    for name, picture in java_dialog().items():
        save(picture, "java", name + ".png")
    for name, picture in bedrock_pictures().items():
        save(picture, "bedrock", name + ".png")
    shutil.copy(os.path.join(OUT, "icons", "close.png"), os.path.join(OUT, "bedrock"))
    if len(sys.argv) < 2:
        sys.exit()
    for name, source in [("big", "6x10"), ("small", "5x7")]:
        sheet, widths = letters(os.path.join(sys.argv[1], source + "-ISO8859-1.pcf.gz"), CLEARER if name == "small" else {})
        save(sheet, "java", name + ".png")
        with open(os.path.join(OUT, "java", name + ".bin"), "wb") as f:
            f.write(widths)
