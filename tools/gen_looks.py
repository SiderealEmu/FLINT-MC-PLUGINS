#!/usr/bin/env python3
"""Draws the looks of the panels (shared/panels/assets/looks/<look>) and writes what the library has
to know of them (shared/panels/src/looks.rs):

    python3 tools/gen_looks.py [sheet.png]

A look is what a plugin's screens are made to look like: a logbook, a blackboard, a riveted plate. It
has a picture of the whole screen (`back.png`, 336 by 162) and boxes in six tones for what can be
clicked: `card`, `row`, `foot` and `tab`, one tone under the other. Java shows them as letters of a
font. Bedrock stretches `box_<tone>.png`. With a file name the looks are also drawn side by side there.
"""

import os
import sys

import numpy as np
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "shared", "panels", "assets", "looks")
W, H = 336, 162
# Left of it are the tabs, which stick out behind the sheet.
X0 = 20
TONES = ["grey", "red", "green", "blue", "gold", "dark"]
TINT = {"red": (190, 60, 50), "green": (80, 160, 70), "blue": (70, 120, 190), "gold": (225, 165, 55)}
SIZES = {"card": (73, 20), "row": (148, 20), "foot": (73, 16), "tab": (23, 20), "chip": (48, 16), "plate": (186, 25), "line": (106, 18)}
# What only some looks have: other boxes, and other pictures of the whole screen.
EXTRA = {"book": ["chip"], "chalk": ["line"], "stone": ["chip", "plate", "gem", "dot"]}
MORE = {"book": ["spread", "contents"], "chalk": ["lesson"], "stone": ["dial"]}


def rgb(c, a=255):
    if isinstance(c, tuple):
        return c if len(c) == 4 else (*c, a)
    c = c.lstrip("#")
    return tuple(int(c[i : i + 2], 16) for i in (0, 2, 4)) + (a,)


def noise(w, h, base, amount, cell=1, seed=1):
    r = np.random.RandomState(seed)
    n = np.kron(r.standard_normal((h // cell + 1, w // cell + 1)), np.ones((cell, cell)))[:h, :w]
    a = np.zeros((h, w, 4))
    a[..., :3] = np.array(rgb(base)[:3]) + n[..., None] * amount
    a[..., 3] = 255
    return a


def grain(w, h, base, seed=1, fine=2.2, rough=2.6, cell=5):
    a = noise(w, h, base, fine, 1, seed)
    a[..., :3] += noise(w, h, "000000", rough, cell, seed + 7)[..., :3]
    return a


def img(a):
    return Image.fromarray(np.clip(a, 0, 255).astype("uint8"))


def shade(c, f):
    return tuple(int(max(0, min(255, v * f))) for v in rgb(c)[:3])


def mix(a, b, t):
    return tuple(int(x * (1 - t) + y * t) for x, y in zip(rgb(a)[:3], rgb(b)[:3]))


def rect(d, x, y, w, h, c):
    if w > 0 and h > 0:
        d.rectangle((x, y, x + w - 1, y + h - 1), fill=rgb(c))


def edge(d, x, y, w, h, light, dark):
    rect(d, x, y, w, 1, light), rect(d, x, y, 1, h, light)
    rect(d, x, y + h - 1, w, 1, dark), rect(d, x + w - 1, y, 1, h, dark)


def outline(d, x, y, w, h, c):
    edge(d, x, y, w, h, c, c)


def vignette(a, strength=18, reach=26):
    h, w = a.shape[:2]
    y, x = np.mgrid[0:h, 0:w]
    e = np.minimum(np.minimum(x, w - 1 - x), np.minimum(y, h - 1 - y))
    a[..., :3] -= (np.clip(reach - e, 0, reach) / reach * strength)[..., None]
    return a


def pix(rows, colours):
    im = Image.new("RGBA", (max(map(len, rows)), len(rows)))
    for y, r in enumerate(rows):
        for x, c in enumerate(r):
            if c in colours:
                im.putpixel((x, y), rgb(colours[c]))
    return im


def planks(w, h, base, n, seed=1, across=True, gap=0.55):
    """Boards beside each other, with grain along them."""
    a = grain(w, h, base, seed, 1.5, 1.2, 3)
    long, short = (w, h) if across else (h, w)
    r = np.random.RandomState(seed)
    lines = np.zeros((short, long))
    for y in range(short):
        lines[y] = np.sin(np.arange(long) / r.uniform(14, 40) + r.uniform(0, 6)) * 2.2 + r.standard_normal() * 5
    size = short / n
    for i in range(n):
        lines[int(i * size) : int((i + 1) * size)] += r.uniform(-8, 8)
    a[..., :3] += (lines if across else lines.T)[..., None]
    im = img(a)
    d = ImageDraw.Draw(im)
    for i in range(1, n):
        at = int(i * size)
        for o, f in ((0, gap), (1, 1.25)):
            box = (0, at + o, w, 1) if across else (at + o, 0, 1, h)
            rect(d, *box, shade(base, f))
    return im


def paper(w, h, base, seed=1, worn=14):
    return img(vignette(grain(w, h, base, seed, 1.8, 2.2, 9), worn, 10))


def new():
    im = Image.new("RGBA", (W, H))
    return im, ImageDraw.Draw(im)


def lay(im, what, x, y):
    im.alpha_composite(what.convert("RGBA"), (x, y))


def framed(material, light, dark, line="15110d", wide=5):
    """A slab of something, with an edge."""
    im, d = new()
    im.paste(material, (X0, 0))
    w = W - X0
    outline(d, X0, 0, w, H, line)
    edge(d, X0 + 1, 1, w - 2, H - 2, light, dark)
    if wide:
        edge(d, X0 + wide, wide, w - 2 * wide, H - 2 * wide, dark, light)
    return im, d


def screws(d, c="d9b25a", inset=3, size=2):
    for x in (X0 + inset, W - inset - size):
        for y in (inset, H - inset - size):
            rect(d, x, y, size, size, c)
            rect(d, x + size - 1, y + size - 1, 1, 1, shade(c, 0.5))


def corners(im, light, mid, dark, size=11):
    """Metal on the corners."""
    for cx, sx in ((X0, 1), (W - 1, -1)):
        for cy, sy in ((0, 1), (H - 1, -1)):
            for i in range(size):
                for j in range(size - i):
                    c = light if i in (0,) or j in (0,) else dark if i + j >= size - 2 else mid
                    im.putpixel((cx + sx * i, cy + sy * j), rgb(c))


def rule(d, c, x=28, w=298, y=20):
    rect(d, x, y, w, 1, c)


# ------------------------------------------------------------------ what the screens look like


def notice():
    """A village's notice board: cork in a frame of wood, with a sheet pinned to it."""
    im, d = framed(planks(W - X0, H, "8a5c34", 12, 3), "c08a55", "4a2d16")
    cork = grain(W - X0 - 12, H - 12, "b98a56", 4, 9, 3, 2)
    im.paste(img(vignette(cork, 26, 8)), (X0 + 6, 6))
    outline(d, X0 + 5, 5, W - X0 - 10, H - 10, "3a2210")
    lay(im, paper(302, 17, "f0e3bf", 5, 8), 26, 6)
    outline(d, 26, 6, 302, 17, "b79d68")
    for x, c in ((30, "c23b33"), (322, "3c79b8")):
        rect(d, x - 1, 3, 4, 4, c), rect(d, x, 4, 1, 1, "ffffff"), rect(d, x, 7, 1, 2, "444444")
    return im


def pinned():
    """One large sheet on the same board, for long texts."""
    im = notice()
    lay(im, paper(304, 132, "f3e8c8", 6, 12), 25, 5)
    d = ImageDraw.Draw(im)
    outline(d, 25, 5, 304, 132, "b79d68")
    rect(d, 30, 20, 294, 1, "c9b284")
    for x, c in ((28, "c23b33"), (324, "3c79b8")):
        rect(d, x - 1, 3, 4, 4, c), rect(d, x, 4, 1, 1, "ffffff"), rect(d, x, 7, 1, 2, "444444")
    return im


def velvet():
    """A case of medals: dark cloth behind a golden edge."""
    im, d = framed(planks(W - X0, H, "5a2f1c", 10, 8), "9c5f36", "2c140a")
    cloth = grain(W - X0 - 12, H - 12, "3d1530", 6, 2.4, 1.2, 2)
    im.paste(img(vignette(cloth, 20, 40)), (X0 + 6, 6))
    outline(d, X0 + 5, 5, W - X0 - 10, H - 10, "e2b659"), outline(d, X0 + 4, 4, W - X0 - 8, H - 8, "8d6421")
    corners(im, "f6db8d", "d5a340", "7d5718", 9)
    rule(d, "a8792d")
    return im


def lair():
    """A beast's hide nailed to a wall, with the marks of its claws."""
    im, d = framed(img(grain(W - X0, H, "39332f", 5, 4, 3, 21)), "6b615a", "1c1816", "110e0d")
    hide = vignette(grain(W - X0 - 14, H - 14, "4c2620", 7, 3, 2.5, 22), 14, 36)
    im.paste(img(hide), (X0 + 7, 7))
    outline(d, X0 + 6, 6, W - X0 - 12, H - 12, "20100d")
    for x in range(X0 + 12, W - 12, 12):  # stitches, but not where the title stands
        rect(d, x, H - 10, 6, 1, "a5805e")
    for n in range(4):  # four claws went over it
        x = 262 + n * 15
        for i in range(74):
            w = max(1, int(3.4 * (1 - abs(i - 34) / 40)))
            rect(d, x - i // 3, 32 + n * 3 + i, w, 1, "1e0b09"), rect(d, x - i // 3 + w, 32 + n * 3 + i, 1, 1, "7d443a")
    for x, y in ((X0, 0), (W - 6, 0), (X0, H - 6), (W - 6, H - 6)):  # teeth for nails
        rect(d, x, y, 6, 6, "2b1512"), rect(d, x + 1, y + 1, 4, 4, "e8dcc0"), rect(d, x + 1, y + 1, 2, 2, "fffbe9")
    rule(d, "8f5a44")
    return im


def stars():
    """The night sky, with the signs of the stars."""
    a = grain(W - X0, H, "141a36", 3, 1.6, 1.4, 12)
    y, x = np.mgrid[0:H, 0 : W - X0]
    band = np.exp(-(((y - 0.35 * x - 20) / 34.0) ** 2)) * 22
    a[..., :3] += band[..., None] * np.array([0.9, 0.7, 1.5])
    im, d = framed(img(a), "4b5b98", "0a0d1d", "05060f", 0)
    r = np.random.RandomState(11)
    for _ in range(150):
        c = r.choice(["ffffff", "aab6e8", "ffe9b0", "6f7bb0"])
        im.putpixel((int(r.randint(X0 + 4, W - 4)), int(r.randint(4, H - 4))), rgb(c))
    for sign in ([(240, 26), (262, 34), (281, 27), (300, 44), (288, 70)], [(60, 132), (84, 120), (100, 134), (128, 126)], [(170, 60), (186, 82), (176, 104), (204, 112)]):
        for (x1, y1), (x2, y2) in zip(sign, sign[1:]):
            d.line((x1, y1, x2, y2), fill=rgb("39467c"))
        for x1, y1 in sign:
            rect(d, x1 - 1, y1, 3, 1, "ffe9b0"), rect(d, x1, y1 - 1, 1, 3, "ffe9b0")
    outline(d, X0 + 3, 3, W - X0 - 6, H - 6, "c9a45a")
    rule(d, "5a689f")
    return im


def scroll():
    """A story on a scroll: two rollers, old paper, a seal."""
    im, d = new()
    lay(im, paper(W - X0 - 12, H - 10, "e4cf9c", 9, 30), X0 + 6, 5)
    r = np.random.RandomState(4)
    for y in range(7, H - 7):  # its edges are torn
        for x, s in ((X0 + 6, 1), (W - 7, -1)):
            for i in range(int(r.randint(0, 3))):
                im.putpixel((x + s * i, y), (0, 0, 0, 0))
    for y in (0, H - 7):
        lay(im, planks(W - X0, 7, "7a4a28", 1, 5), X0, y)
        rect(d, X0, y, W - X0, 1, "b57b48"), rect(d, X0, y + 6, W - X0, 1, "3a1f0e"), rect(d, X0, y + 5, W - X0, 1, "54301a")
        for x in (X0, W - 8):
            rect(d, x, y, 8, 7, "c8963c"), rect(d, x, y, 8, 1, "f2cf7e"), rect(d, x, y + 6, 8, 1, "7a5317"), rect(d, x + 3, y + 1, 1, 5, "8f6620")
    rule(d, "b0935a", y=21)
    return im


def log():
    """A captain's log on a desk of dark wood."""
    im, d = framed(planks(W - X0, H, "4b2c1c", 9, 6), "7d5135", "1f1009", wide=0)
    corners(im, "f3d489", "c9993f", "76521a", 13)
    lay(im, paper(302, 148, "ecdfbd", 14, 18), 25, 7)
    outline(d, 25, 7, 302, 148, "6d4d2c")
    for y in range(31, 152, 9):
        rect(d, 27, y, 298, 1, "dccca4")
    rect(d, 25, 20, 302, 1, "a8483a"), rect(d, 25, 22, 302, 1, "a8483a")
    return im


def letter():
    """A traveller's letter, folded often, on stitched leather."""
    im, d = framed(img(grain(W - X0, H, "6b4226", 5, 3, 3, 3)), "97653f", "3a2010", wide=0)
    for x in range(X0 + 6, W - 6, 7):
        rect(d, x, 3, 4, 1, "d9b987"), rect(d, x, H - 4, 4, 1, "d9b987")
    for y in range(6, H - 6, 7):
        rect(d, X0 + 3, y, 1, 4, "d9b987"), rect(d, W - 4, y, 1, 4, "d9b987")
    lay(im, paper(300, 148, "e9d8b0", 3, 24), 26, 7)
    for x in (126, 226):
        rect(d, x, 7, 1, 148, "d2bd8d"), rect(d, x + 1, 7, 1, 148, "f3e6c5")
    rect(d, 26, 81, 300, 1, "d2bd8d"), rect(d, 26, 82, 300, 1, "f3e6c5")
    rule(d, "b0935a")
    return im


def steel():
    """An armourer's plate: steel with rivets, and a strap over it."""
    a = grain(W - X0, H, "50565f", 8, 1.2, 1.0, 2)
    a[..., :3] += (np.random.RandomState(2).standard_normal(H) * 3)[:, None, None]
    im, d = framed(img(vignette(a, 16, 30)), "8b939e", "24272c", "101215", 4)
    strap = img(grain(W - X0 - 2, 17, "6e3b22", 3, 3, 2, 2))
    lay(im, strap, X0 + 1, 5)
    rect(d, X0 + 1, 5, W - X0 - 2, 1, "a26541"), rect(d, X0 + 1, 21, W - X0 - 2, 1, "2b150b")
    for x in range(X0 + 6, W - 6, 6):
        rect(d, x, 7, 3, 1, "c99b6b"), rect(d, x, 19, 3, 1, "c99b6b")
    for x in range(X0 + 8, W - 6, 28):
        for y in (H - 5,):
            rect(d, x, y, 3, 3, "a7afba"), rect(d, x + 1, y + 1, 2, 2, "3a3f47")
    return im


def runes():
    """A codex of old magic: ink-blue velvet in a frame of dark metal, with a ring of signs."""
    im, d = framed(img(grain(W - X0, H, "3a3346", 13, 2.2, 1.6, 3)), "7c6c98", "15111c", "0b0810")
    a = grain(W - X0 - 12, H - 12, "1a1633", 21, 1.6, 1.2, 9)
    y, x = np.mgrid[0 : H - 12, 0 : W - X0 - 12]
    glow = np.exp(-(((x - 152) / 110.0) ** 2 + ((y - 78) / 60.0) ** 2)) * 14
    a[..., :3] += glow[..., None] * np.array([1.3, 0.8, 1.9])
    im.paste(img(vignette(a, 14, 40)), (X0 + 6, 6))
    for r, c in ((66, "3a2f66"), (62, "2b2450"), (40, "33295c")):  # the rings, quiet behind the words
        d.ellipse((178 - r, 84 - r, 178 + r, 84 + r), outline=rgb(c))
    sign = np.random.RandomState(5)
    for i in range(16):
        t = i * np.pi / 8
        cx, cy = 178 + 51 * np.cos(t), 84 + 51 * np.sin(t)
        for _ in range(3):
            x1, y1, x2, y2 = (int(v) for v in sign.randint(-4, 5, 4))
            d.line((cx + x1, cy + y1, cx + x2, cy + y2), fill=rgb("43376f"))
    outline(d, X0 + 5, 5, W - X0 - 10, H - 10, "c8a2f0"), outline(d, X0 + 4, 4, W - X0 - 8, H - 8, "4d3a72")
    corners(im, "f2dcff", "b48ae0", "4a2f78", 9)
    rule(d, "5a4590")
    return im


def ender():
    """The End: pale stone round the dark between the islands."""
    im, d = framed(img(grain(W - X0, H, "d9dc9d", 5, 4, 6, 4)), "f4f6cf", "8d905c", "2a1a35")
    a = grain(W - X0 - 14, H - 14, "160d22", 9, 1.6, 2.2, 8)
    im.paste(img(a), (X0 + 7, 7))
    outline(d, X0 + 6, 6, W - X0 - 12, H - 12, "a879a8"), outline(d, X0 + 5, 5, W - X0 - 10, H - 10, "5d3d60")
    r = np.random.RandomState(8)
    for _ in range(90):
        im.putpixel((int(r.randint(X0 + 9, W - 9)), int(r.randint(9, H - 9))), rgb(r.choice(["7b4fa0", "c78be8", "4c3266", "3f8c86"])))
    for x in (X0, W - 9):  # the rods in its corners
        for y in (0, H - 9):
            rect(d, x, y, 9, 9, "a879a8"), outline(d, x, y, 9, 9, "3d2742"), rect(d, x + 3, y + 3, 3, 3, "ffe9ff")
    rule(d, "5d3d60")
    return im


def sky():
    """The panel of an airship: striped cloth, wood, and brass."""
    im, d = framed(planks(W - X0, H, "6d4527", 8, 4), "a87447", "33200f")
    w = W - X0 - 12
    for i in range(0, w, 26):
        c = "e9e0c8" if i // 26 % 2 else "8fb6cf"
        lay(im, img(grain(min(26, w - i), H - 12, c, i + 1, 1.8, 1.2, 3)), X0 + 6 + i, 6)
    edge(d, X0 + 5, 5, w + 2, H - 10, "2a180a", "c49a5c")
    lay(im, img(grain(302, 15, "b98a3a", 6, 2, 2, 2)), 25, 5)
    edge(d, 25, 5, 302, 15, "f1cf84", "6d4c17")
    screws(d, "e9c875")
    return im


def ledger():
    """A village's ledger: green cloth, lined paper."""
    im, d = framed(img(grain(W - X0, H, "33583a", 4, 3, 1.5, 2)), "5c8a62", "162a1a", wide=0)
    corners(im, "e6c57c", "b48a3c", "6b4c17", 9)
    lay(im, paper(302, 150, "efe8d2", 8, 12), 25, 6)
    for y in range(31, 154, 7):
        rect(d, 25, y, 302, 1, "d3dccb")
    rect(d, 25, 21, 302, 1, "6f9b73")
    rect(d, 25, 6, 302, 1, "ffffff"), outline(d, 24, 5, 304, 152, "1c3521")
    return im


def deed():
    """The deed to a piece of land: a surveyor's drawing on parchment, under a seal of wax."""
    im, d = framed(planks(W - X0, H, "5a4129", 7, 6), "8b6a45", "2f2012", wide=0)
    lay(im, paper(302, 150, "ecdcb4", 11, 20), 25, 6)
    outline(d, 27, 8, 298, 146, "b79a62"), outline(d, 29, 10, 294, 142, "d3bd88")
    line = rgb("d9c594")
    for x1, y1, x2, y2 in ((29, 62, 120, 50), (120, 50, 136, 10), (120, 50, 158, 112), (158, 112, 322, 84), (158, 112, 146, 151), (236, 98, 222, 10)):
        d.line((x1, y1, x2, y2), fill=line)  # what is whose
    for x, y in ((120, 50), (158, 112), (236, 98), (222, 40)):
        rect(d, x - 1, y - 1, 3, 3, "c4a868")
    for r, c in ((9, "6f1712"), (8, "a92a20"), (6, "8d1f18"), (5, "b83a2d")):
        d.ellipse((310 - r, 124 - r, 310 + r, 124 + r), fill=rgb(c))
    rect(d, 307, 121, 7, 1, "e07b66"), rect(d, 310, 119, 1, 10, "8d1f18")
    rule(d, "b0935a", x=34, w=292)
    return im


def lens():
    """Something looked at closely: glass in a ring of brass."""
    im, d = framed(img(grain(W - X0, H, "8d6b33", 5, 2, 2, 2)), "e4be74", "49330f", "1c1204")
    y, x = np.mgrid[0 : H - 14, 0 : W - X0 - 14]
    a = grain(W - X0 - 14, H - 14, "1f3442", 3, 1, 1, 10)
    a[..., :3] += (np.exp(-(((x + y * 1.5 - 150) / 26.0) ** 2)) * 16 + np.exp(-(((x + y * 1.5 - 205) / 9.0) ** 2)) * 13)[..., None]
    im.paste(img(vignette(a, 20, 20)), (X0 + 7, 7))
    outline(d, X0 + 6, 6, W - X0 - 12, H - 12, "2b1d08")
    screws(d, "ffe2a3")
    rule(d, "4d7184")
    return im


def sea():
    """Through a ship's window: deep water behind a rim of copper."""
    im, d = framed(img(grain(W - X0, H, "a35f3f", 7, 3, 4, 3)), "dc9a75", "4b2616", "1d0d07")
    y, x = np.mgrid[0 : H - 16, 0 : W - X0 - 16]
    a = grain(W - X0 - 16, H - 16, "123f56", 3, 1, 1, 9)
    a[..., :3] += ((1 - y / H) * 26 + np.sin(x / 17.0 + np.sin(y / 9.0) * 1.4) * 4)[..., None] * np.array([0.5, 1.0, 1.1])
    im.paste(img(a), (X0 + 8, 8))
    outline(d, X0 + 7, 7, W - X0 - 14, H - 14, "2c140b")
    r = np.random.RandomState(5)
    for _ in range(26):
        x1, y1 = int(r.randint(X0 + 12, W - 14)), int(r.randint(12, H - 14))
        d.ellipse((x1, y1, x1 + int(r.randint(1, 4)), y1 + int(r.randint(1, 4))), outline=rgb("4f93a8"))
    for x1 in range(X0 + 16, W - 8, 34):
        for y1 in (2, H - 5):
            rect(d, x1, y1, 3, 3, "f0b996"), rect(d, x1 + 1, y1 + 1, 2, 2, "6a3823")
    for y1 in range(30, H - 20, 32):
        for x1 in (X0 + 2, W - 5):
            rect(d, x1, y1, 3, 3, "f0b996"), rect(d, x1 + 1, y1 + 1, 2, 2, "6a3823")
    rule(d, "2f7388")
    return im


def land(im, d, seed, water, shore, green, line):
    """A bit of a map: shores and hills."""
    r = np.random.RandomState(seed)
    y, x = np.mgrid[0:148, 0:302]
    f = np.zeros((148, 302))
    for _ in range(9):
        a, b, p, q = r.uniform(0.01, 0.055), r.uniform(0.01, 0.055), *r.uniform(0, 6, 2)
        f += np.sin(x * a + p) * np.cos(y * b + q)
    a = np.array(im.crop((25, 7, 327, 155))).astype(float)
    for low, c, t in ((-99, water, 0.5), (0.4, shore, 0.45), (0.8, green, 0.4), (2.4, line, 0.18)):
        m = f > low
        a[m, :3] = a[m, :3] * (1 - t) + np.array(rgb(c)[:3]) * t if low > -99 else a[m, :3]
    rim = (f > 0.4) & ~np.roll(np.roll(f > 0.4, 1, 0), 1, 1)
    a[rim, :3] = a[rim, :3] * 0.6 + np.array(rgb(line)[:3]) * 0.4
    im.paste(img(a), (25, 7))


def rose(im, x, y, dark, light):
    lay(im, pix(["......d......", "......dl.....", ".....ddl.....", "..d..ddl..d..", "...dddddld...", "...dddllld...", "dddddd.llllll", "...ldddlld...", "...dllddld...", "..d..ldd..d..", ".....ldd.....", "......dl.....", "......d......"], {"d": dark, "l": light}), x, y)


def atlas():
    """A map on a table."""
    im, d = framed(planks(W - X0, H, "70492a", 9, 2), "a8754a", "35200f", wide=0)
    lay(im, paper(302, 148, "e8d9ae", 6, 20), 25, 7)
    land(im, d, 3, "b9cfd0", "e0c98e", "b7c48a", "7a5b34")
    for x in range(25, 327, 50):
        rect(d, x, 7, 1, 148, "c9b585")
    for y in range(31, 155, 42):
        rect(d, 25, y, 302, 1, "c9b585")
    outline(d, 25, 7, 302, 148, "6d4d2c")
    return im


def field():
    """An explorer's own map: a rag of paper with a cross on it, held by a knife's nails."""
    im, d = framed(img(grain(W - X0, H, "5b5a46", 3, 3, 3, 3)), "85846a", "2b2a1e", wide=0)
    lay(im, paper(302, 150, "dfc995", 12, 40), 25, 6)
    land(im, d, 9, "dfc995", "d3b77c", "c3a868", "6b4a26")
    r = np.random.RandomState(6)
    for x in range(25, 327):
        for y, s in ((6, 1), (155, -1)):
            for i in range(int(r.randint(0, 3))):
                im.putpixel((x, y + s * i), rgb("4c4b39"))
    path = [(60, 128), (92, 112), (120, 120), (160, 98), (204, 106), (248, 84), (282, 92)]
    for (x1, y1), (x2, y2) in zip(path, path[1:]):
        n = 5
        for i in range(n):
            rect(d, int(x1 + (x2 - x1) * i / n), int(y1 + (y2 - y1) * i / n), 3, 1, "9c3b28")
    for i in range(-4, 5):
        rect(d, 290 + i, 96 + i, 2, 1, "a8281c"), rect(d, 290 + i, 96 - i, 2, 1, "a8281c")
    for x in (30, 320):
        rect(d, x, 8, 3, 3, "c9cdd2"), rect(d, x + 1, 9, 2, 2, "555a60")
    rule(d, "a8864e")
    return im


def machine():
    """A machine's housing: andesite, brass and a wheel."""
    im, d = framed(img(grain(W - X0, H, "7f8480", 5, 2.4, 3, 4)), "b3b8b2", "3a3d3a", "1b1d1b")
    lay(im, img(vignette(grain(302, 134, "4a4e4b", 9, 1.6, 1.4, 3), 14, 10)), 25, 23)
    edge(d, 24, 22, 304, 136, "2a2c2a", "a4a9a3")
    lay(im, img(grain(304, 16, "b5893c", 4, 2, 2.4, 2)), 24, 5)
    edge(d, 24, 5, 304, 16, "f3cf7c", "684a15")
    for x in range(300, 326):
        for y in range(6, 20):
            pass
    screws(d, "e7c06a")
    y, x = np.mgrid[0:H, 0:W]
    dist, turn = np.hypot(x - 306, y - 146), np.arctan2(y - 146, x - 306)
    wheel = ((dist < 19) & ((dist > 14) | (np.cos(turn * 10) > 0))) & (dist > 6) | ((dist >= 19) & (dist < 23) & (np.cos(turn * 10) > 0.2))
    a = np.array(im).astype(float)
    m = wheel & (x > 25) & (x < 327) & (y > 24) & (y < 157)
    a[m, :3] = a[m, :3] * 0.72 + np.array([30, 30, 26])
    im = img(a)
    return im


def clip():
    """A tester's clipboard."""
    im, d = framed(planks(W - X0, H, "9b6b3e", 5, 7), "cf9c68", "4f3115", wide=0)
    lay(im, paper(300, 150, "f4f4ef", 5, 6), 26, 8)
    outline(d, 26, 8, 300, 150, "b9b9b0")
    for y in range(40, 158, 10):
        rect(d, 28, y, 296, 1, "e1e6ec")
    rect(d, 146, 0, 60, 7, "7d858f"), edge(d, 146, 0, 60, 7, "c4cbd3", "3c4148"), rect(d, 168, 2, 16, 2, "3c4148")
    rule(d, "c2492f", y=21)
    return im


def helm():
    """A shipwright's plan: white lines on blue."""
    im, d = framed(planks(W - X0, H, "5d3b22", 9, 5), "94663f", "2a180b", wide=0)
    lay(im, img(vignette(grain(302, 148, "1f4d85", 4, 1.6, 1.5, 6), 16, 18)), 25, 7)
    for x in range(35, 327, 10):
        rect(d, x, 8, 1, 146, "2a5a94")
    for y in range(17, 155, 10):
        rect(d, 26, y, 300, 1, "2a5a94")
    white = rgb("7ea6d6")
    d.arc((150, 60, 330, 190), 180, 300, fill=white), d.line((60, 132, 300, 132), fill=white), d.line((72, 132, 92, 150), fill=white), d.line((92, 150, 270, 150), fill=white), d.line((270, 150, 300, 132), fill=white)
    for x in (120, 190, 245):
        d.line((x, 132, x, 70), fill=white)
    outline(d, 27, 9, 298, 144, "7ea6d6"), outline(d, 25, 7, 302, 148, "14335c")
    rule(d, "7ea6d6")
    return im


def crate():
    """The lid of a crate: rough boards, iron bands, a name burnt in."""
    im, d = framed(planks(W - X0, H, "a77a48", 7, 9), "d6a975", "5b3c1d", "2a1a0b", 0)
    for x in (X0 + 2, W - 8):
        lay(im, img(grain(6, H - 2, "5b6068", 3, 2, 2, 2)), x, 1)
        edge(d, x, 1, 6, H - 2, "939aa5", "2a2d32")
        for y in range(8, H - 6, 24):
            rect(d, x + 2, y, 2, 2, "c3cad4")
    lay(im, planks(298, 24, "a77a48", 1, 12), 28, 8)  # no gap between boards under the words
    rect(d, 28, 20, 298, 1, "6d4722"), rect(d, 28, 21, 298, 1, "c99c67")
    return im


def drawers():
    """A cabinet of small drawers with brass plates."""
    im, d = framed(planks(W - X0, H, "6a4329", 1, 4), "9f6d48", "2c190c", wide=0)
    lay(im, img(grain(302, 14, "caa04e", 5, 2, 2, 2)), 25, 5)
    edge(d, 25, 5, 302, 14, "f8dc95", "6f501a")
    for r in range(6):
        for c in range(4):
            x, y, h = 26 + 75 * c, (29 + 21 * r if r < 5 else 137), (20 if r < 5 else 19)
            lay(im, planks(75, h + 1, "7d5236", 1, 10 + 7 * r + c), x, y)
            edge(d, x, y, 75, h + 1, "a87653", "3b2212")
    return im


def sketch():
    """A naturalist's sketchbook, bound with rings."""
    im, d = framed(img(grain(W - X0, H, "3e4a3a", 3, 3, 2, 3)), "65745f", "1b211a", wide=0)
    lay(im, paper(302, 150, "f3ecd8", 7, 12), 25, 6)
    outline(d, 25, 6, 302, 150, "9d9478")
    pencil = "d6cbb0"
    for x, y, s in ((292, 122, 1.0), (276, 40, 0.7)):  # leaves
        for i in range(-20, 21):
            w = (1 - (i / 20) ** 2) * 9 * s
            for t in (-w, w):
                px, py = int(x + i * s * 0.9 + t * 0.5), int(y - i * s * 0.6 + t)
                rect(d, px, py, 1, 1, pencil)
        d.line((x - 18 * s, y + 12 * s, x + 18 * s, y - 12 * s), fill=rgb(pencil))
    for y in range(12, H - 10, 10):
        rect(d, X0 + 1, y, 6, 2, "c6ccd4"), rect(d, X0 + 1, y + 2, 6, 1, "5a6069"), rect(d, X0 + 6, y - 1, 2, 4, "2b2f28")
    rule(d, "a89d7c", x=34, w=292)
    return im


def garden():
    """A gardener's bed: soil between boards, with a sign of light wood."""
    im, d = framed(planks(W - X0, H, "94683a", 12, 8), "c99a62", "4c3115", "231507")
    soil = grain(W - X0 - 12, H - 12, "4a3020", 6, 5, 4, 3)
    y, x = np.mgrid[0 : H - 12, 0 : W - X0 - 12]
    soil[..., :3] += (np.sin(y / 21.0 * 2 * np.pi) * 6)[..., None]
    im.paste(img(soil), (X0 + 6, 6))
    r = np.random.RandomState(3)
    for _ in range(34):  # something comes up
        x1, y1 = int(r.randint(X0 + 10, W - 12)), int(r.choice([26, H - 9]))
        rect(d, x1, y1, 1, 3, "5fa03d"), rect(d, x1 - 1, y1 - 1, 1, 1, "7cc24f"), rect(d, x1 + 1, y1 - 1, 1, 1, "7cc24f")
    lay(im, planks(302, 16, "d3ac74", 1, 3), 25, 5)
    edge(d, 25, 5, 302, 16, "f0cf9c", "7a5427")
    return im


def table():
    """A card on a chequered cloth."""
    im, d = framed(img(grain(W - X0, H, "f1ece2", 4, 1.2, 1, 2)), "ffffff", "8c2f2a", "4a1512", 0)
    a = np.array(im).astype(float)
    y, x = np.mgrid[0:H, 0:W]
    for m in ((x // 6) % 2 == 0, (y // 6) % 2 == 0):
        m = m & (x > X0) & (x < W - 1) & (y > 0) & (y < H - 1)
        a[m, :3] = a[m, :3] * 0.55 + np.array([186, 52, 46]) * 0.45
    im = img(a)
    d = ImageDraw.Draw(im)
    lay(im, paper(300, 148, "fbf3df", 6, 9), 26, 7)
    outline(d, 26, 7, 300, 148, "a98b52"), outline(d, 28, 9, 296, 144, "d9bf86")
    for x1, sx in ((29, 1), (322, -1)):
        for y1, sy in ((10, 1), (151, -1)):
            for i in range(6):
                rect(d, x1 + sx * i, y1 + sy * (5 - i), 1, 1, "c79a4a")
    rule(d, "c79a4a")
    return im


def leaf(w, h, seed, gutter):
    """A page of a book, darker towards the fold."""
    a = noise(w, h, "ead9ae", 2.2, 1, seed)
    a[..., :3] += noise(w, h, "000000", 2.5, 6, seed + 9)[..., :3]
    x, y = np.arange(w), np.arange(h)
    fold = (w - 1 - x) if gutter == "right" else x
    out = x if gutter == "right" else w - 1 - x
    a[..., :3] -= (np.clip(14 - fold, 0, 14) ** 1.45)[None, :, None] * np.array([1.35, 1.5, 1.6])
    a[..., :3] -= (np.clip(4 - np.minimum(np.minimum(y, h - 1 - y)[:, None], out[None, :]), 0, 4) * 5)[..., None] * np.array([0.8, 1, 1.4])
    return img(a)


def book():
    """An open book, bound in green with corners of gold."""
    im, d = new()
    x0, bw = 17, W - 17
    lay(im, img(noise(bw, H, "22635b", 2.2, 1, 3)), x0, 0)
    edge(d, x0, 0, bw, H, "0d2b29", "0d2b29"), edge(d, x0 + 1, 1, bw - 2, H - 2, "3d8a80", "17433e")
    for x, y in ((x0, 0), (W - 1, 0), (x0, H - 1), (W - 1, H - 1)):
        im.putpixel((x, y), (0, 0, 0, 0))
    corners(im, "f8dc8c", "e8bd58", "9a6c22", 9)
    mid = x0 + bw // 2
    pw = mid - x0 - 5
    for i, c in enumerate(["a58a58", "cdb684", "b79c67"]):  # the leaves below the open ones
        rect(d, x0 + 3 + i, 4 + i, pw + 2 - i, H - 6 - i, c), rect(d, mid, 4 + i, pw + 2 - i, H - 6 - i, c)
    lay(im, leaf(pw - 1, H - 11, 11, "right"), x0 + 6, 5), lay(im, leaf(pw - 1, H - 11, 12, "left"), mid, 5)
    rect(d, mid - 1, 5, 1, H - 11, "8d7446")
    return im


def hole(im, x, y, w, h):
    d = ImageDraw.Draw(im)
    rect(d, x, y, w, h, "c9b07c"), rect(d, x + 1, y + 1, w - 1, h - 1, "f6ebcb"), rect(d, x + 1, y + 1, w - 2, h - 2, "dcc794")


def spread():
    """The book open at an item: places for many things on the left, and a recipe on the right."""
    im = book()
    d = ImageDraw.Draw(im)
    for i in range(48):
        hole(im, 28 + i % 8 * 17, 36 + i // 8 * 18, 18, 18)
    search(im)
    r = 186
    hole(im, r, 11, 38, 38)
    rect(d, r + 4, 66, 136, 1, "c4a970")
    for i in range(9):
        hole(im, r + 4 + i % 3 * 18, 75 + i // 3 * 18, 18, 18)
    lay(im, pix(["......aa....", "......aaa...", "......aaaa..", "aaaaaaaaaaa.", "aaaaaaaaaaaa", "aaaaaaaaaaa.", "......aaaa..", "......aaa...", "......aa...."], {"a": "a58a58"}), r + 67, 97)
    hole(im, r + 87, 89, 26, 26)
    return im


def search(im):
    d = ImageDraw.Draw(im)
    rect(d, 28, 21, 136, 13, "a98c55"), rect(d, 29, 22, 135, 12, "fbf3da"), rect(d, 29, 22, 134, 11, "f5e8c4")
    lay(im, pix([".aaa...", "a...a..", "a...a..", "a...a..", ".aaaa..", "....aa.", ".....aa"], {"a": "6b5230"}), 31, 24)


def contents():
    """The book open at its first pages."""
    im = book()
    search(im)
    d = ImageDraw.Draw(im)
    for x in (28, 186):
        for i in range(6):
            for dot in range(x + 20, x + 136, 3):
                rect(d, dot, 53 + 18 * i, 1, 1, "c4a970")
    return im


def dashed(w, h, c):
    im = Image.new("RGBA", (w, h))
    r = np.random.RandomState(w * h)
    for x in range(w):
        for y in range(h):
            if (x in (0, w - 1)) != (y in (0, h - 1)) and r.rand() < 0.88:
                im.putpixel((x, y), rgb(c, 215))
    return im


def chalk():
    """A blackboard in a frame of wood, with a tray below."""
    a = noise(W, H, "9a6a3c", 3, 1, 5)
    a[..., :3] += np.sin(np.arange(H) * 1.9)[:, None, None] * 5
    im = img(a)
    d = ImageDraw.Draw(im)
    outline(d, 0, 0, W, H, "3d2412"), outline(d, 1, 1, W - 2, H - 2, "c99561")
    rect(d, 6, 6, W - 12, H - 32, "4b2d17")
    b = noise(W - 14, H - 34, "26402f", 1.6, 1, 8)
    b[..., :3] += noise(W - 14, H - 34, "000000", 2.4, 9, 4)[..., :3]
    r = np.random.RandomState(3)
    for _ in range(26):  # chalk that was wiped off
        y, x = r.randint(0, H - 38), r.randint(0, W - 70)
        b[y : y + 3, x : x + r.randint(20, 60), :3] += r.uniform(2, 6)
    im.paste(img(b), (7, 7))
    rect(d, 3, H - 25, W - 6, 1, "5a3519"), rect(d, 3, H - 24, W - 6, 1, "d3a06b")
    for y, c in ((H - 19, "f4f1e6"), (H - 13, "f0c35c"), (H - 7, "7fb7d8")):
        rect(d, 9, y, 11, 3, c), rect(d, 9, y + 3, 11, 1, "6b4120")
    for x, y in ((3, 3), (W - 5, 3), (3, H - 5), (W - 5, H - 5)):
        rect(d, x, y, 2, 2, "e8c48f")
    return im


def lesson():
    """The blackboard with a frame of chalk for the moving picture."""
    im = chalk()
    lay(im, dashed(196, 100, "eef0e4"), 124, 9), lay(im, dashed(98, 1, "eef0e4"), 14, 21)
    return im


def plaster():
    """A box of pictures and dials: soft grey with bright lines, for settings."""
    im, d = framed(img(grain(W - X0, H, "2b2e3a", 3, 1, 1, 6)), "4f5468", "14151b", "0a0b0f", 4)
    rule(d, "e0b04a")
    return im


def slate():
    """A stone with signs cut into it, and light in them."""
    im, d = framed(img(grain(W - X0, H, "4a4d57", 2, 3.0, 3.5, 4)), "7b8090", "2b2d35", "17181d", 0)
    signs = [["a.a", "a.a", "aaa", "..a", "..a"], ["aaa", "a..", "aa.", "a..", "aaa"], [".a.", "a.a", "a.a", ".a.", ".a."], ["a..", "aa.", "a.a", "aa.", "a.."], ["a.a", ".a.", "a.a", ".a.", "a.a"], ["aaa", ".a.", ".a.", "a.a", "a.a"]]
    for i in range(18):
        lay(im, Image.new("RGBA", (5, 7), rgb("59d8d2", 34)), 30 + i * 17, 153 if i % 2 else 153)
        lay(im, pix(signs[(i * 5) % 6], {"a": "59d8d2"}), 31 + i * 17, 154)
    rule(d, "3b8a88")
    return im


def dial():
    """The stone with a dial cut into it."""
    im = slate()
    stone = img(grain(W, H, "4a4d57", 2, 3.0, 3.5, 4))
    im = stone.copy()
    d = ImageDraw.Draw(im)
    outline(d, 0, 0, W, H, "17181d"), edge(d, 1, 1, W - 2, H - 2, "7b8090", "2b2d35")
    cx, cy, rad = 69, 79, 53
    y, x = np.mgrid[0:H, 0:W]
    far = np.hypot(x - cx, y - cy)
    b = np.array(im).astype(float)

    def tint(m, keep, add):
        b[m, :3] = b[m, :3] * keep + np.array(add)

    tint(far < rad, 0.45, [8, 14, 22]), tint((far >= rad) & (far < rad + 5), 0.8, [22, 24, 28])
    tint(abs(far - rad - 5) < 0.6, 0, [23, 24, 29]), tint(abs(far - rad) < 0.6, 0, [20, 22, 28])
    for ring in (19, 38):
        tint(abs(far - ring) < 0.5, 0.6, [24, 70, 72])
    tint(((x == cx) | (y == cy)) & (far < rad), 0.6, [24, 70, 72])
    im = img(b)
    lay(im, pix(["...a...", "..aaa..", "..aaa..", ".aaaaa.", ".aa.aa.", "aa...aa"], {"a": "ffffff"}), cx - 3, cy - 3)
    return im


# The colours of the stones on the dial, one for each line of the list.
GEMS = [(70, 200, 200), (235, 140, 50), (238, 150, 190), (130, 205, 70), (160, 90, 210), (225, 230, 235)]


def gem(c):
    light, dark = tuple(min(255, int(v * 1.35) + 40) for v in c), tuple(int(v * 0.65) for v in c)
    return pix([".....k.....", "....klk....", "...kllmk...", "...kllmk...", "..kllmmdk..", "..kllmmdk..", "..kllmmdk..", "..kllmmdk..", "..klmmddk..", "...klmdk...", "...klmdk...", "....kdk....", ".....k....."], {"k": "17181d", "l": light, "m": c, "d": dark})


def dot(c):
    im = Image.new("RGBA", (9, 9))
    for y in range(9):
        for x in range(9):
            q = abs(x - 4) + abs(y - 4)
            if q <= 4:
                im.putpixel((x, y), (20, 22, 28, 255) if q == 4 else tuple(min(255, int(v * (1.35 if x + y < 8 else 0.95))) for v in c) + (255,))
    return im


def under(pictures):
    out = Image.new("RGBA", (pictures[0].width, sum(p.height for p in pictures)))
    y = 0
    for p in pictures:
        lay(out, p, 0, y)
        y += p.height
    return out


def ribbon(c):
    c = rgb(c)[:3]
    im = Image.new("RGBA", (23, 20))
    d = ImageDraw.Draw(im)
    rect(d, 1, 0, 22, 20, shade(c, 0.5)), rect(d, 0, 1, 23, 18, shade(c, 0.5)), rect(d, 1, 1, 22, 18, c), rect(d, 1, 1, 22, 1, shade(c, 1.4))
    return im


# name: (picture, colours of the title, the words and the quiet words, of a box and the words on it,
# Bedrock's codes for the title, the words, the quiet words and those on a box, the words behind the
# button that closes it)
LOOKS = {
    "notice": (notice, ("7a2d1c", "f7ecd0", "e8d3a6"), ("efe2be", "4a3420"), "4fq0"),
    "pinned": (pinned, ("7a2d1c", "3f2d1b", "8b7146"), ("efe2be", "4a3420"), "4000"),
    "velvet": (velvet, ("f3cf73", "f0e2d6", "c19ab2"), ("5d2847", "fbeedd"), "6f7f"),
    "lair": (lair, ("ffcf8a", "f6e6d6", "c79f8b"), ("7a4a35", "fff0dc"), "6f7f"),
    "stars": (stars, ("ffe9b0", "e4e9ff", "95a2d8"), ("2a3566", "eef1ff"), "ef7f"),
    "scroll": (scroll, ("7c2418", "3f2a16", "8d6f41"), ("c9a866", "38230f"), "4000"),
    "log": (log, ("7c2418", "33271c", "85694a"), ("71492d", "f7e8c8"), "400f"),
    "letter": (letter, ("8a4a1c", "3f2a16", "8d6f41"), ("a9764a", "fff3da"), "400f"),
    "steel": (steel, ("ffe0a8", "f0f3f7", "b4bcc7"), ("6a717c", "ffffff"), "ef7f"),
    "ender": (ender, ("f3c6ff", "f1e8f7", "ab8fbf"), ("4c2f61", "f9ecff"), "df7f"),
    "runes": (runes, ("f0c8ff", "efe9ff", "a99cd0"), ("4a3a80", "fbf4ff"), "df7f"),
    "sky": (sky, ("4a2c0c", "2d3d4a", "56707f"), ("a9752f", "fff3d6"), "000f"),
    "deed": (deed, ("7a2016", "3b2a16", "86683a"), ("7c5a30", "fff1d2"), "400f"),
    "ledger": (ledger, ("22502c", "27332a", "6f8571"), ("4f7d57", "f3fbef"), "200f"),
    "lens": (lens, ("ffdf94", "e9f4fa", "9fbccb"), ("8d6b33", "fff6e0"), "ef7f"),
    "sea": (sea, ("ffc9a5", "e6f7fb", "93c3d2"), ("1d6379", "ecfbff"), "6fbf"),
    "atlas": (atlas, ("7c2418", "3a2b18", "7a6238"), ("8a6236", "fff1d4"), "400f"),
    "field": (field, ("8c1f14", "3d2914", "7f5f34"), ("6c5a33", "fbeecb"), "400f"),
    "machine": (machine, ("3b2706", "eef0ea", "aeb4ab"), ("a27b37", "fff5dc"), "0f7f"),
    "clip": (clip, ("a8331d", "23272c", "737b84"), ("dfe3e8", "23272c"), "4080"),
    "helm": (helm, ("ffffff", "eaf3ff", "a9c8ee"), ("2f68a8", "ffffff"), "ffbf"),
    "crate": (crate, ("3d210b", "3d210b", "6b4722"), ("7c5229", "ffeccb"), "000f"),
    "drawers": (drawers, ("4a2f0a", "ffeccf", "d8b48c"), ("e7d3a2", "3b2510"), "0f70"),
    "sketch": (sketch, ("4b5d2e", "3a372c", "857d63"), ("dcd3b6", "3a372c"), "2080"),
    "garden": (garden, ("3f2408", "f4e8d2", "c9ab85"), ("5d8a3a", "f6ffe8"), "0f7f"),
    "table": (table, ("9c2a22", "4a3526", "94785a"), ("b8433a", "fff5e6"), "408f"),
    "book": (book, ("8a2f22", "3f2d1b", "8b7146"), ("80583a", "fff3da"), "4000"),
    "chalk": (chalk, ("f3cf6e", "eef0e4", "9fc3a8"), ("c58f58", "3d2412"), "ef70"),
    "plain": (plaster, ("e0b04a", "ffffff", "a5abbd"), ("3b3f50", "ffffff"), "6f7f"),
    "stone": (slate, ("7ff0e6", "ffffff", "c4ccd6"), ("636872", "ffffff"), "bf7f"),
}


def box(w, h, face, light, dark, line):
    im = Image.new("RGBA", (w, h))
    d = ImageDraw.Draw(im)
    rect(d, 1, 0, w - 2, h, line), rect(d, 0, 1, w, h - 2, line)
    rect(d, 1, 1, w - 2, h - 2, face)
    edge(d, 1, 1, w - 2, h - 2, light, dark)
    return im


def toned(base, tone):
    if tone == "grey":
        return rgb(base)[:3]
    bright = sum(rgb(base)[:3]) / 3
    if tone == "dark":
        return mix(base, "6b6b6b" if bright > 150 else "17181c", 0.45)
    return mix(base, TINT[tone], 0.42 if bright > 150 else 0.6)


def boxes(size, base):
    w, h = size
    out = Image.new("RGBA", (w, h * len(TONES)))
    for i, t in enumerate(TONES):
        c = toned(base, t)
        lay(out, box(w, h, c, shade(c, 1.35), shade(c, 0.7), shade(c, 0.32)), 0, i * h)
    return out


def close(base):
    c = rgb(base)[:3]
    return box(84, 20, c, shade(c, 1.35), shade(c, 0.7), shade(c, 0.32))


def few(im, n=56):
    """With so few colours that the file is small."""
    return im.quantize(n, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).convert("RGBA") if n else im


def save(im, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    im.save(path, optimize=True)


def small(im, path, n=128):
    a = np.array(im)
    q = im.convert("RGB").quantize(n, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).convert("RGB")
    out = np.dstack([np.array(q), a[..., 3]])
    out[a[..., 3] == 0] = 0
    save(Image.fromarray(out), path)


def painted(im, x, w):
    """How far a letter moves the pen: past the last column that has something in it, and one more."""
    a = np.array(im)[:, x : x + w, 3]
    return int(np.where(a.any(0))[0][-1]) + 2


def sheet(name, kind, key):
    """Six pictures, one under the other: a tone each (or a colour, for stones)."""
    if kind == "gem":
        return under([gem(c) for c in GEMS])
    if kind == "dot":
        return under([dot(c) for c in GEMS])
    if kind == "line":  # The lesson one is at has a frame of chalk.
        return under([dashed(106, 18, "f3cf6e") if t == "gold" else Image.new("RGBA", (106, 18), (0, 0, 0, 0)) for t in TONES])
    if name == "book" and kind == "tab":
        return under([ribbon(c) for c in ("80583a", "a5382c", "4f7d38", "3c6494", "c08a2b", "6b5230")])
    return boxes(SIZES[kind], key)


def main():
    rust = ["//! What the looks are like. Written by `tools/gen_looks.py`: do not change it here.", "", "use crate::look::{Look, look};", ""]
    backs = {}
    for name, (draw, (title, ink, dim), (key, on_key), codes) in LOOKS.items():
        to = os.path.join(OUT, name)
        ways = []
        for extra in ["back", *MORE.get(name, [])]:
            back = draw() if extra == "back" else globals()[extra]()
            small(back, f"{to}/{extra}.png")
            ways.append([painted(back, 0, W // 2), painted(back, W // 2, W // 2)])
        backs[name] = Image.open(f"{to}/back.png").convert("RGBA")
        kinds = ["card", "row", "foot", "tab", *EXTRA.get(name, [])]
        for kind in kinds:
            made = sheet(name, kind, key)
            # The game measures a letter by its last column with something in it: this cannot be seen.
            for t in range(6):
                at = (made.width - 1, (t + 1) * made.height // 6 - 1)
                if made.getpixel(at)[3] == 0:
                    made.putpixel(at, (0, 0, 0, 1))
            save(made, f"{to}/{kind}.png")
        stones = [k for k in kinds if k in ("gem", "dot")]
        for kind in stones:  # Bedrock takes them one by one.
            for n, c in enumerate(GEMS):
                save(globals()[kind](c), f"{to}/{kind}_{n}.png")
        save(close(key), f"{to}/close.png")
        for t in TONES:
            c = toned(key, t)
            save(box(8, 8, c, shade(c, 1.35), shade(c, 0.7), shade(c, 0.32)), f"{to}/box_{t}.png")
        about = " ".join(draw.__doc__.split())
        dark = lambda c: str(sum(rgb(c)[:3]) / 3 < 128).lower()
        quiet = "%02x%02x%02x" % mix(on_key, key, 0.3)
        files = " ".join(f'"{n}"' for n in kinds)
        more = ", ".join(f'"{n}"' for n in ["back", *MORE.get(name, [])])
        ones = " ".join(f'"{k}_{n}"' for k in stones for n in range(6))
        rust += [
            f"/// {about}",
            f"#[rustfmt::skip]",
            f'pub static {name.upper()}: Look = look!("{name}", [{more}], {ways}, [{files}], [{ones}], ["{title}", "{ink}", "{dim}", "{on_key}", "{quiet}"], "{codes}", [{dark(title)}, {dark(ink)}, {dark(on_key)}]);',
        ]
    open(os.path.join(HERE, "..", "shared", "panels", "src", "looks.rs"), "w").write("\n".join(rust) + "\n")
    if len(sys.argv) > 1:
        k, across = 2, 4
        rows = (len(backs) + across - 1) // across
        out = Image.new("RGB", (across * (W * k + 12), rows * (H * k + 26)), (60, 90, 60))
        d = ImageDraw.Draw(out)
        for i, (name, b) in enumerate(backs.items()):
            x, y = i % across * (W * k + 12) + 6, i // across * (H * k + 26) + 18
            b = b.copy()
            for t in range(4):
                lay(b, Image.open(f"{OUT}/{name}/tab.png").crop((0, 20 * [4, 0, 0, 0][t], 23, 20 * [4, 0, 0, 0][t] + 20)), 0, 31 + 21 * t)
                for r in range(3):
                    lay(b, Image.open(f"{OUT}/{name}/card.png").crop((0, 20 * ((r + t) % 6), 73, 20 * ((r + t) % 6) + 20)), 28 + 75 * t, 31 + 21 * r)
                lay(b, Image.open(f"{OUT}/{name}/foot.png").crop((0, 0, 73, 16)), 28 + 75 * t, 139)
            big = b.resize((W * k, H * k), 0)
            out.paste(big, (x, y), big)
            d.text((x, y - 13), name, fill=(255, 255, 255))
        out.save(sys.argv[1])


if __name__ == "__main__":
    main()
