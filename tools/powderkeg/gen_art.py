#!/usr/bin/env python3
"""Draws everything the Powderkeg plugin shows: the weapons, their ammunition, the guns on their carriages, the smoke.

    python3 tools/powderkeg/gen_art.py            # plugins/powderkeg/assets and src/art.rs
    python3 tools/powderkeg/gen_art.py sheet.png  # one picture of all items as well

Weapons are drawn as Armsmaster's are, along the picture's diagonal: t goes from the butt (lower left) to the muzzle, s
across it, down to where the trigger is. In the hand a picture lies on its other side, so there it is turned over.
Needs Pillow.
"""
import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "armsmaster"))
from gen_art import RAMPS, Art  # noqa: E402
from PIL import Image, ImageDraw  # noqa: E402

ROOT = Path(__file__).resolve().parents[2] / "plugins/powderkeg"

ROUND = lambda t, s: 0.95 if s < -0.035 else 0.55 if s < -0.012 else 0.1  # noqa: E731


def lock(a, t, g, x, cocked, s=0.0):
    """The plate, the cock with its flint, the pan, and the trigger in its guard."""
    a.ring(t - 0.03, s + 0.085, 0.052, 0.026, g)
    a.dot(t - 0.03, s + 0.075, g, 1)
    a.poly([(t - 0.08, s - 0.005), (t + 0.09, s - 0.005), (t + 0.07, s + 0.045), (t - 0.06, s + 0.045)], g, lambda t, s: 0.7)
    back = -0.09 if cocked else 0.0
    a.ribbon([(t - 0.03, s), (t - 0.045 + back * 0.6, s - 0.06), (t + 0.01 + back, s - 0.115)], [0.045, 0.04, 0.05], g)
    a.dot(t + 0.03 + back, s - 0.11, x, 4)
    a.poly([(t + 0.05, s - 0.09), (t + 0.085, s - 0.09), (t + 0.085, s), (t + 0.05, s)], g, lambda t, s: 0.9)


def long_gun(a, m, w, g, x, cocked, muzzle=0.97, thick=0.062, fore=0.8, butt=0.13, bell=0.0, bands=(0.55, 0.72), bayonet=False, mark=False):
    at = 0.34
    a.fill(lambda t, s: at - 0.02 <= t <= muzzle and abs(s + 0.022) <= thick / 2 + bell * max(0, (t - muzzle + 0.24) / 0.24), m, ROUND)
    a.poly([(0.075, 0.0), (0.06, butt), (0.11, butt), (0.25, 0.062), (0.4, 0.05), (fore, 0.036), (fore, 0.0), (0.36, -0.004), (0.24, -0.02)], w, lambda t, s: 0.8 if s < 0.02 else 0.35)
    a.poly([(0.07, 0.0), (0.055, butt), (0.085, butt), (0.1, 0.0)], g, lambda t, s: 0.7)
    for b in bands:
        a.fill(lambda t, s: abs(t - b) < 0.017 and -0.05 < s < 0.045, g, lambda t, s: 0.8)
    if mark:
        a.disc(0.2, 0.035, 0.032, x)
    if bayonet:
        a.poly([(0.8, 0.012), (0.98, 0.0), (0.98, 0.012), (0.86, 0.045), (0.8, 0.045)], "iron", lambda t, s: 0.95)
    lock(a, at, g, x, cocked)


def musket(a, m, w, g, x, cocked, v=0):
    long_gun(a, m, w, g, x, cocked, mark=v)


def bayonet_musket(a, m, w, g, x, cocked, v=0):
    # (Shorter, so that the blade has room before it.)
    long_gun(a, m, w, g, x, cocked, muzzle=0.8, fore=0.66, bands=(0.5, 0.63))
    a.poly([(0.74, -0.005), (0.8, -0.005), (0.99, 0.0), (0.8, 0.045), (0.74, 0.03)], "iron", lambda t, s: 1.0 if s < 0.012 else 0.45)


def rifle(a, m, w, g, x, cocked, v=0):
    long_gun(a, m, w, g, x, cocked, thick=0.05, fore=0.92, butt=0.15, bands=(0.5, 0.68, 0.88), mark=True)
    a.dot(0.95, -0.06, g, 4)
    a.dot(0.46, -0.06, g, 4)


def blunderbuss(a, m, w, g, x, cocked, v=0):
    long_gun(a, m, w, g, x, cocked, muzzle=0.86, thick=0.085, bell=0.055, fore=0.62, bands=(0.5,), mark=v)
    a.fill(lambda t, s: 0.83 <= t <= 0.875 and abs(s + 0.022) <= 0.1, g if not v else x, ROUND)


def hand_mortar(a, m, w, g, x, cocked, v=0):
    long_gun(a, m, w, g, x, cocked, muzzle=0.56, thick=0.08, fore=0.5, bands=(), mark=v)
    a.fill(lambda t, s: 0.52 <= t <= 0.79 and abs(s + 0.022) <= 0.105, m, lambda t, s: 0.95 if s < -0.07 else 0.6 if s < 0.0 else 0.15)
    for b in (0.55, 0.78):
        a.fill(lambda t, s: abs(t - b) < 0.02 and abs(s + 0.022) <= 0.12, g if not v else x, lambda t, s: 0.8 if s < 0 else 0.3)


def grip(a, w, g, at):
    """The grip of a pistol."""
    a.ribbon([(at + 0.12, 0.02), (at - 0.03, 0.035), (at - 0.1, 0.12), (at - 0.1, 0.2)], [0.075, 0.085, 0.085, 0.1], w, lambda t, s: 0.75 if s < 0.05 else 0.45)
    a.disc(at - 0.1, 0.215, 0.055, g)


def pistol(a, m, w, g, x, cocked, v=0):
    at = 0.44
    if v:
        a.fill(lambda t, s: at <= t <= 0.93 and abs(s - 0.03) <= 0.033, m, lambda t, s: 0.5 if s < 0.03 else 0.1)
    a.fill(lambda t, s: at - 0.02 <= t <= 0.93 and abs(s + 0.025) <= 0.036, m, ROUND)
    a.poly([(at - 0.05, -0.01), (0.78 if not v else 0.6, 0.0), (0.76 if not v else 0.58, 0.045), (at - 0.05, 0.06)], w, lambda t, s: 0.7)
    a.fill(lambda t, s: 0.9 <= t <= 0.94 and -0.075 < s < (0.03 if not v else 0.075), g, lambda t, s: 0.8)
    grip(a, w, g if not v else x, at)
    lock(a, at, g, x, cocked, 0.005)


def ducksfoot(a, m, w, g, x, cocked, v=0):
    at = 0.42
    ways = (-0.3, -0.1, 0.1, 0.3) if not v else (-0.4, -0.27, -0.13, 0.0, 0.13, 0.27, 0.4)
    for k in ways:
        a.ribbon([(at + 0.04, k * 0.12), (0.88 - abs(k) * 0.28, k * 0.62)], [0.062, 0.062] if not v else [0.045, 0.05], m, lambda t, s, k=k: 0.85 if s < k * 0.6 * (t - 0.42) / 0.45 else 0.3)
    a.poly([(at - 0.05, -0.05), (at + 0.12, -0.09), (at + 0.12, 0.09), (at - 0.05, 0.06)], g, lambda t, s: 0.75 if s < 0 else 0.4)
    grip(a, w, g if not v else x, at)
    lock(a, at - 0.03, g, x, cocked, 0.01)


# name: (how it is drawn, barrel, stock, fittings, what is special about it, its size in the picture)
GUNS = {
    "pistol": (pistol, "iron", "wood", "gold", "stone"),
    "ducksfoot": (ducksfoot, "iron", "dark", "gold", "stone"),
    "musket": (musket, "iron", "wood", "iron", "stone"),
    "bayonet_musket": (bayonet_musket, "iron", "wood", "gold", "stone"),
    "rifle": (rifle, "netherite", "leather", "gold", "sun"),
    "blunderbuss": (blunderbuss, "gold", "dark", "iron", "stone"),
    "hand_mortar": (hand_mortar, "copper", "wood", "iron", "stone"),
}
FAMOUS = {
    "last_word": (pistol, "netherite", "dark", "gold", "red"),
    "grand_quack": (ducksfoot, "gold", "leaf", "iron", "sun"),
    "kings_reply": (musket, "gold", "crimson", "gold", "moon"),
    "far_thunder": (rifle, "storm", "dark", "moon", "storm"),
    "dragons_breath": (blunderbuss, "ember", "coal", "gold", "ember"),
    "doorknocker": (hand_mortar, "tide", "dark", "bone", "sun"),
}


def turned_over(im):
    """The same with its trigger on the other side of the diagonal."""
    n = im.width
    out = Image.new("RGBA", im.size)
    for x in range(n):
        for y in range(n):
            out.putpixel((n - 1 - y, n - 1 - x), im.getpixel((x, y)))
    return out


# ---------- ammunition and the like ----------


def ball(a, r=0.27, ramp="coal", t=0.5, s=0.0):
    a.disc(t, s, r, ramp)


def fuse_on(a, t=0.76, s=0.0, lit=True):
    a.ribbon([(t - 0.05, s), (t + 0.05, s - 0.02), (t + 0.09, s + 0.04)], [0.045, 0.04, 0.035], "bone")
    if lit:
        a.disc(t + 0.1, s + 0.05, 0.035, "ember", lambda t, s: 1.0)


def paper_cartridge(a):
    a.rod(0.24, 0.74, "bone", 0.15)
    a.disc(0.74, 0, 0.075, "stone")
    for t in (0.3, 0.6):
        a.fill(lambda u, s: abs(u - t) < 0.02 and abs(s) < 0.085, "red", lambda t, s: 0.6)


def scatter_cartridge(a):
    a.rod(0.24, 0.66, "red", 0.21)
    for t, s in ((0.7, -0.06), (0.7, 0.05), (0.78, 0.0), (0.66, 0.0)):
        a.disc(t, s, 0.05, "stone")
    a.fill(lambda u, s: 0.24 <= u < 0.32 and abs(s) < 0.115, "gold", lambda t, s: 0.8 if s < 0 else 0.3)


def grenade(a):
    ball(a, 0.2, "coal", 0.47)
    a.poly([(0.64, -0.06), (0.71, -0.06), (0.71, 0.06), (0.64, 0.06)], "iron", lambda t, s: 0.6)
    fuse_on(a)


def smoke_bomb(a):
    ball(a, 0.2, "stone", 0.47)
    a.fill(lambda t, s: abs(t - 0.47) < 0.035 and abs(s) < 0.2, "moon", lambda t, s: 0.7)
    a.poly([(0.64, -0.06), (0.71, -0.06), (0.71, 0.06), (0.64, 0.06)], "bone", lambda t, s: 0.6)
    fuse_on(a)


def fire_pot(a):
    ball(a, 0.21, "copper", 0.45)
    a.poly([(0.62, -0.09), (0.7, -0.11), (0.7, 0.11), (0.62, 0.09)], "copper", lambda t, s: 0.9 if s < 0 else 0.4)
    a.disc(0.77, 0.0, 0.085, "ember", lambda t, s: 0.95 if t < 0.78 else 0.6)
    a.dot(0.86, 0.02, "ember", 3)


def round_shot(a):
    ball(a, 0.24)


def grape_shot(a):
    for t, s in ((0.36, -0.1), (0.36, 0.1), (0.52, 0.0), (0.52, -0.18), (0.52, 0.18), (0.68, -0.09), (0.68, 0.09)):
        a.disc(t, s, 0.095, "coal")
    a.poly([(0.22, -0.13), (0.29, -0.15), (0.29, 0.15), (0.22, 0.13)], "leather", lambda t, s: 0.7)


def shell(a):
    ball(a, 0.24, "coal", 0.45)
    a.fill(lambda t, s: abs(t - 0.45) < 0.03 and abs(s) < 0.235, "red", lambda t, s: 0.7)
    a.poly([(0.66, -0.055), (0.72, -0.055), (0.72, 0.055), (0.66, 0.055)], "gold", lambda t, s: 0.7)
    fuse_on(a)


def fire_shot(a):
    ball(a, 0.24, "coal")
    for pts in ([(0.3, -0.1), (0.45, -0.02), (0.55, -0.12)], [(0.42, 0.18), (0.5, 0.04), (0.66, 0.08)], [(0.45, -0.02), (0.5, 0.04)]):
        a.ribbon(pts, [0.04, 0.04], "ember", lambda t, s: 0.9)


def rocket(a):
    a.rod(0.1, 0.55, "wood", 0.05)
    a.rod(0.42, 0.8, "red", 0.17)
    a.poly([(0.8, -0.12), (0.97, 0.0), (0.8, 0.12)], "bone", lambda t, s: 0.9 if s < 0 else 0.4)
    a.fill(lambda t, s: 0.42 <= t < 0.48 and abs(s) < 0.09, "gold", lambda t, s: 0.8 if s < 0 else 0.3)


def linstock(a):
    a.rod(0.08, 0.8, "wood", 0.075)
    a.ribbon([(0.72, -0.05), (0.76, 0.05), (0.8, -0.05), (0.86, 0.04), (0.92, 0.0)], [0.045] * 5, "bone")
    a.disc(0.94, 0.0, 0.045, "ember", lambda t, s: 1.0)


THINGS = [paper_cartridge, scatter_cartridge, grenade, smoke_bomb, fire_pot, round_shot, grape_shot, shell, fire_shot, rocket, linstock]


# ---------- models ----------


def grained(name, ramp, seed, how):
    """A texture of 16 by 16: planks, metal, cloth."""
    r = random.Random(f"powderkeg {seed}")
    im = Image.new("RGBA", (16, 16))
    c = RAMPS[ramp]
    for y in range(16):
        base = r.random()
        for x in range(16):
            if how == "planks":
                k = 1 if y % 5 == 4 else 2 if (base + r.random() * 0.5) < 0.75 else 3
            elif how == "metal":
                k = 2 if r.random() < 0.8 else r.choice((1, 3))
            elif how == "hoop":
                k = 3 if y % 4 == 0 else 2 if y % 4 < 3 else 1
            else:
                k = 2 if (x + y) % 2 else 1
            im.putpixel((x, y), c[k])
    im.save(ROOT / "assets/models" / f"{name}.png")


def textures():
    grained("oak", "wood", "oak", "planks")
    grained("tar", "dark", "tar", "planks")
    grained("iron", "coal", "iron", "metal")
    grained("steel", "stone", "steel", "metal")
    grained("bronze", "gold", "bronze", "metal")
    grained("red", "red", "red", "cloth")
    grained("rope", "bone", "rope", "cloth")
    grained("ember", "ember", "ember", "metal")
    for name, tones in {"smoke": (176, 190, 204, 214), "smoke_light": (208, 220, 230, 238), "soot": (66, 74, 82, 92), "soot_light": (104, 112, 122, 132)}.items():
        r = random.Random(f"powderkeg {name}")
        im = Image.new("RGBA", (16, 16))
        for x in range(16):
            for y in range(16):
                v = r.choice(tones)
                im.putpixel((x, y), (v, v - 2, v - 6, 255))
        im.save(ROOT / "assets/models" / f"{name}.png")
    im = Image.new("RGBA", (16, 16), (12, 11, 14, 255))
    im.save(ROOT / "assets/models/bore.png")
    # A trail of powder, seen from above.
    r = random.Random("powderkeg trail")
    im = Image.new("RGBA", (16, 16))
    for _ in range(120):
        x, y = min(15, max(0, int(r.gauss(7.5, 3.2)))), min(15, max(0, int(r.gauss(7.5, 3.2))))
        im.putpixel((x, y), RAMPS["coal"][r.choice((0, 1, 1, 2, 3))])
    im.save(ROOT / "assets/models/trail.png")
    spark = Image.new("RGBA", (8, 8))
    d = ImageDraw.Draw(spark)
    d.rectangle((2, 2, 5, 5), (255, 150, 30, 255))
    d.rectangle((3, 3, 4, 4), (255, 244, 190, 255))
    spark.save(ROOT / "assets/models/spark.png")
    dash = Image.new("RGBA", (8, 8))
    ImageDraw.Draw(dash).rectangle((2, 2, 5, 5), (226, 224, 216, 255))
    dash.save(ROOT / "assets/models/wisp.png")


def box(lo, hi, side, turn=None, ends=None):
    """`turn`: (axis, degrees, origin). `ends`: another picture on the faces to the north and south."""
    size = [min(16, b - a) for a, b in zip(lo, hi)]
    across = {"north": (0, 1), "south": (0, 1), "east": (2, 1), "west": (2, 1), "up": (0, 2), "down": (0, 2)}
    faces = {f: {"uv": [0, 0, round(size[u], 2), round(size[v], 2)], "texture": "#" + (ends if ends and f in ("north", "south") else side)} for f, (u, v) in across.items()}
    e = {"from": [round(v, 2) for v in lo], "to": [round(v, 2) for v in hi], "faces": faces}
    if turn:
        e["rotation"] = {"axis": turn[0], "angle": turn[1], "origin": turn[2]}
    return e


def moved(boxes, dx, dy, dz):
    out = json.loads(json.dumps(boxes))
    for e in out:
        for k in ("from", "to"):
            e[k] = [round(a + b, 2) for a, b in zip(e[k], (dx, dy, dz))]
        if "rotation" in e:
            e["rotation"]["origin"] = [a + b for a, b in zip(e["rotation"]["origin"], (dx, dy, dz))]
    return out


def pipe(z0, z1, r, side, ends=None, cx=8, cy=8):
    """A round length of barrel, of two boxes that cross."""
    k = r * 0.62
    return [box([cx - r, cy - k, z0], [cx + r, cy + k, z1], side, ends=ends), box([cx - k, cy - r, z0 + 0.02], [cx + k, cy + r, z1 - 0.02], side, ends=ends)]


def wheel(x0, x1, y, z, r):
    return [box([x0, y - r, z - r], [x1, y + r, z + r], "tar"), box([x0 + 0.05, y - r, z - r], [x1 - 0.05, y + r, z + r], "tar", ("x", 45, [8, y, z])), box([x0 - 0.3, y - 0.7, z - 0.7], [x1 + 0.3, y + 0.7, z + 0.7], "iron")]


# The muzzle is to the south, so that a gun points away from who puts it down. The barrels turn about the middle.
def models():
    cannon_barrel = (
        pipe(-4, -2.2, 1.1, "iron") + pipe(-2.4, 0, 3.4, "iron") + pipe(0, 8, 3.0, "metal") + pipe(7.4, 8.6, 3.3, "iron") + pipe(8, 19, 2.6, "metal")
        + pipe(19, 22, 3.0, "iron") + pipe(21.9, 22.1, 1.6, "bore") + [box([3.2, 7.2, 7.2], [12.8, 8.8, 8.8], "iron")]
    )
    cheeks = []
    for x in (3.0, 11.0):
        cheeks += [box([x, 3, 0], [x + 2, 6, 15], "oak"), box([x, 6, 3], [x + 2, 8.5, 14], "oak"), box([x, 8.5, 5.5], [x + 2, 10.2, 12], "oak")]
    cannon_carriage = cheeks + [box([5, 3, 2], [11, 5, 13], "oak"), box([1.4, 2, 2.2], [14.6, 3.2, 3.8], "tar"), box([1.4, 2, 11.2], [14.6, 3.2, 12.8], "tar")]
    for z in (3.0, 12.0):
        cannon_carriage += wheel(0.6, 2.4, 2.4, z, 2.0) + wheel(13.6, 15.4, 2.4, z, 2.0)

    mortar_barrel = pipe(2, 5, 3.6, "iron") + pipe(5, 14, 4.4, "metal") + pipe(13.4, 15.4, 4.9, "iron") + pipe(15.3, 15.5, 3.2, "bore") + [box([2.4, 7, 7], [13.6, 9, 9], "iron")]
    mortar_carriage = [box([1, 0, 0], [15, 3, 16], "oak"), box([1.4, 3, 3], [3.6, 9.4, 13], "tar"), box([12.4, 3, 3], [14.6, 9.4, 13], "tar"), box([0.8, 1, -0.4], [15.2, 2, 0], "iron"), box([0.8, 1, 16], [15.2, 2, 16.4], "iron")]

    swivel_barrel = pipe(-3, 0, 0.8, "oak") + pipe(0, 3, 2.0, "iron") + pipe(3, 15, 1.6, "metal") + pipe(14.4, 16.4, 2.1, "iron") + pipe(16.3, 16.5, 1.1, "bore") + [box([5, 7.4, 7.4], [11, 8.6, 8.6], "iron")]
    swivel_carriage = [box([5, 0, 5], [11, 1.5, 11], "iron"), box([7, 1.5, 7], [9, 6, 9], "iron"), box([4.6, 5, 7.2], [11.4, 6.2, 8.8], "iron"), box([4.6, 6.2, 7.2], [5.8, 10.6, 8.8], "iron"), box([10.2, 6.2, 7.2], [11.4, 10.6, 8.8], "iron")]

    rack_barrel = [box([1.5, 3, -2], [14.5, 4, 15], "oak"), box([1.5, 12, -2], [14.5, 13, 15], "oak"), box([1.5, 4, -1], [2.5, 12, 14], "tar"), box([13.5, 4, -1], [14.5, 12, 14], "tar")]
    for i in range(3):
        for j in range(3):
            x, y = 3.2 + i * 3.4, 4.4 + j * 2.6
            rack_barrel.append(box([x, y, -1.5], [x + 2.8, y + 2.2, 14.5], "red", ends="bore"))
    rack_carriage = [box([3, 2, 0], [5, 4, 15], "oak"), box([11, 2, 0], [13, 4, 15], "oak"), box([3, 4, 6], [5, 10, 10], "oak"), box([11, 4, 6], [13, 10, 10], "oak"), box([0.6, 2.4, 7.2], [15.4, 3.6, 8.8], "tar")] + wheel(-0.6, 1.0, 3.2, 8, 3.2) + wheel(15.0, 16.6, 3.2, 8, 3.2)

    out = {}
    for name, barrel, carriage, high, rest in (
        ("cannon", cannon_barrel, cannon_carriage, 2.6, 0),
        ("mortar", mortar_barrel, mortar_carriage, 0.6, 45),
        ("swivel", swivel_barrel, swivel_carriage, 1.4, 0),
        ("rack", rack_barrel, rack_carriage, 2.0, 22.5),
    ):
        out[f"{name}_barrel"], out[f"{name}_carriage"] = barrel, carriage
        up = moved(barrel, 0, high, 0)
        if rest:
            for e in up:
                e["rotation"] = {"axis": "x", "angle": -rest, "origin": [8, 8 + high, 8]}
        out[name] = carriage + up
    # What is left in the block while its gun is an entity that turns: a bit in the middle of the barrel.
    out["speck"] = [box([7.6, 8, 7.6], [8.4, 8.8, 8.4], "iron")]
    out["keg"] = [box([3, 0, 3], [13, 14, 13], "oak"), box([2, 2, 4], [14, 12, 12], "oak"), box([4, 2, 2], [12, 12, 14], "oak")]
    for y in (2.6, 10):
        out["keg"] += [box([1.7, y, 3.7], [14.3, y + 1.4, 12.3], "iron"), box([3.7, y + 0.02, 1.7], [12.3, y + 1.38, 14.3], "iron"), box([2.8, y + 0.01, 2.8], [13.2, y + 1.39, 13.2], "iron")]
    out["keg"] += [box([1.85, 5.2, 6], [14.15, 8.8, 10], "red"), box([6, 5.2, 1.85], [10, 8.8, 14.15], "red"), box([7.3, 14, 7.3], [8.7, 16, 8.7], "rope")]
    # What flies.
    round_ = lambda r, side: [box([8 - r, 8 - r * 0.6, 8 - r * 0.6], [8 + r, 8 + r * 0.6, 8 + r * 0.6], side), box([8 - r * 0.6, 8 - r, 8 - r * 0.6], [8 + r * 0.6, 8 + r, 8 + r * 0.6], side), box([8 - r * 0.6, 8 - r * 0.6, 8 - r], [8 + r * 0.6, 8 + r * 0.6, 8 + r], side)]  # noqa: E731
    out["ball"] = round_(3.0, "iron")
    out["hot_ball"] = round_(3.0, "ember") + [box([5.8, 5.8, 5.8], [10.2, 10.2, 10.2], "iron")]
    out["bomb"] = round_(2.4, "iron") + [box([7.4, 10.2, 7.4], [8.6, 11.4, 8.6], "rope"), box([7.5, 11.4, 7.5], [8.5, 12.3, 8.5], "ember")]
    out["smoke_ball"] = round_(2.4, "steel") + [box([7.4, 10.2, 7.4], [8.6, 11.8, 8.6], "rope")]
    out["pot"] = round_(2.5, "red") + [box([6.6, 10.2, 6.6], [9.4, 12, 9.4], "ember")]
    out["flying_rocket"] = pipe(6, 14, 1.7, "red") + pipe(14, 16.4, 1.0, "rope") + [box([7.6, 6.2, -6], [8.4, 7.0, 8], "oak")] + pipe(5, 6.02, 1.3, "ember")
    # Smoke, as lumps of blocks.
    for k in "abc":
        r = random.Random(f"powderkeg puff {k}")
        lumps = [box([3, 3, 3], [13, 13, 13], "side")]
        for i in range(6):
            w = r.choice((5, 6, 7))
            m = [r.randint(0, 16 - w) for _ in range(3)]
            m[i % 3] = -2 if i < 3 else 18 - w
            lumps.append(box(m, [v + w for v in m], "light" if i % 2 else "side"))
        out[f"puff_{k}"] = lumps
    for name, boxes in out.items():
        (ROOT / "assets/models" / f"{name}.json").write_text(json.dumps({"elements": boxes}, separators=(",", ":")))


def main():
    items = ROOT / "assets/items"
    made = []
    for name, (kind, *look) in {**GUNS, **FAMOUS}.items():
        for end, cocked in (("", False), ("_loaded", True)):
            a = Art()
            kind(a, *look, cocked, v=1 if name in FAMOUS else 0)
            made += [(name + end, a.image()), (name + end + "_hand", turned_over(a.image()))]
    for kind in THINGS:
        a = Art()
        kind(a)
        made.append((kind.__name__, a.image()))
    for name, im in made:
        im.save(items / f"{name}.png")
    textures()
    models()
    rows = "\n".join(f'    ("{n}", include_bytes!("../assets/items/{n}.png")),' for n, _ in made)
    (ROOT / "src/art.rs").write_text(
        "//! The pictures of the items, drawn by `tools/powderkeg/gen_art.py`, which writes this list too.\n\n"
        f"pub static ART: &[(&str, &[u8])] = &[\n{rows}\n];\n\n"
        "/// The picture of a name.\npub fn art(name: &str) -> &'static [u8] {\n    ART.iter().find(|a| a.0 == name).map_or(&[], |a| a.1)\n}\n"
    )
    if len(sys.argv) > 1:
        shown = [m for m in made if not m[0].endswith("_hand")]
        sheet = Image.new("RGBA", (8 * 140, (len(shown) + 7) // 8 * 150), (110, 116, 126, 255))
        for i, (n, im) in enumerate(shown):
            big = im.resize((128, 128), Image.NEAREST)
            sheet.paste(big, (i % 8 * 140 + 6, i // 8 * 150 + 4), big)
            ImageDraw.Draw(sheet).text((i % 8 * 140 + 6, i // 8 * 150 + 134), n, fill="white")
        sheet.save(sys.argv[1])


if __name__ == "__main__":
    main()
