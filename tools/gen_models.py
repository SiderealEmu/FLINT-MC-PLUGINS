"""Draws the Create port's own models of turning parts (shapes and pictures of our own;
Create's assets are All Rights Reserved) into plugins/create/assets/models/.

Every model turns round its y axis (bottom to top) and is posed for x or z.
Run: python3 tools/gen_models.py
"""
import json
import math
import os
import random

from PIL import Image

OUT = os.path.join(os.path.dirname(__file__), "..", "plugins", "create", "assets", "models")
FACES = ("north", "south", "east", "west", "up", "down")


def box(frm, to, tex, rot=None):
    sizes = [to[i] - frm[i] for i in range(3)]
    uv = {
        "north": (sizes[0], sizes[1]), "south": (sizes[0], sizes[1]),
        "east": (sizes[2], sizes[1]), "west": (sizes[2], sizes[1]),
        "up": (sizes[0], sizes[2]), "down": (sizes[0], sizes[2]),
    }
    e = {"from": [round(v, 3) for v in frm], "to": [round(v, 3) for v in to],
         "faces": {f: {"uv": [0, 0, round(min(16, uv[f][0]), 3), round(min(16, uv[f][1]), 3)], "texture": f"#{tex}"} for f in FACES}}
    if rot:
        e["rotation"] = {"origin": [8, 8, 8], "axis": "y", "angle": rot}
    return e


def axle(ends=(0, 16)):
    return box([6, ends[0], 6], [10, ends[1], 10], "axle")


def cog(radius, thick, teeth_angles, tooth_w, hub):
    """A wheel round y: a disc (two crossed squares), teeth as bars through the middle."""
    els = [axle()]
    lo, hi = 8 - thick / 2, 8 + thick / 2
    r = radius - 1.5
    for a in (0, 45):
        els.append(box([8 - r * 0.92, lo + 0.2, 8 - r * 0.38], [8 + r * 0.92, hi - 0.2, 8 + r * 0.38], "wheel", a or None))
        els.append(box([8 - r * 0.38, lo + 0.2, 8 - r * 0.92], [8 + r * 0.38, hi - 0.2, 8 + r * 0.92], "wheel", a or None))
    for a in teeth_angles:
        if abs(a) <= 45:
            els.append(box([8 - radius, lo, 8 - tooth_w / 2], [8 + radius, hi, 8 + tooth_w / 2], "tooth", a or None))
        else:
            b = a - 90 if a > 0 else a + 90
            els.append(box([8 - tooth_w / 2, lo, 8 - radius], [8 + tooth_w / 2, hi, 8 + radius], "tooth", b or None))
    els.append(box([8 - hub, lo - 0.5, 8 - hub], [8 + hub, hi + 0.5, 8 + hub], "hub"))
    return els


def to_north(els):
    """The same shape with what faced up facing north (a block model's front), as Flint
    turns a block model that faces: its north side is the block's front."""
    remap = {"up": "north", "down": "south", "north": "down", "south": "up", "east": "east", "west": "west"}
    out = []
    for e in els:
        f, t = e["from"], e["to"]
        n = {"from": [f[0], f[2], 16 - t[1]], "to": [t[0], t[2], 16 - f[1]],
             "faces": {remap[k]: v for k, v in e["faces"].items()}}
        if "rotation" in e:
            n["rotation"] = {"origin": [8, 8, 8], "axis": "z", "angle": -e["rotation"]["angle"]}
        out.append(n)
    return out


def crank():
    """A hand crank turning round y, its back at y 0: a stub of axle, a hub, an arm and a
    handle."""
    return [box([6, 0, 6], [10, 6, 10], "axle"), box([5, 5, 5], [11, 8, 11], "hub"),
            box([7, 6, 5.5], [15, 9, 10.5], "arm"), box([12, 9, 6.5], [15, 15, 9.5], "knob")]


def valve():
    """A valve handle turning round y: an axle stub, a hub, two crossed spokes and a rim."""
    els = [box([6, 0, 6], [10, 6, 10], "axle"), box([5.5, 5, 5.5], [10.5, 9, 10.5], "hub"),
           box([1, 6, 7], [15, 8, 9], "handle"), box([7, 6, 1], [9, 8, 15], "handle")]
    r, w = 7, 1.6
    for a in (None, 45):
        els += [box([8 - r * 0.42, 6, 8 - r], [8 + r * 0.42, 8, 8 - r + w], "handle", a),
                box([8 - r * 0.42, 6, 8 + r - w], [8 + r * 0.42, 8, 8 + r], "handle", a),
                box([8 - r, 6, 8 - r * 0.42], [8 - r + w, 8, 8 + r * 0.42], "handle", a),
                box([8 + r - w, 6, 8 - r * 0.42], [8 + r, 8, 8 + r * 0.42], "handle", a)]
    return els


def water_wheel():
    """A water wheel turning round y: an axle, a hub and eight paddles."""
    els = [axle(), box([4, 2, 4], [12, 14, 12], "hub")]
    for a in (None, 45):
        els.append(box([-2, 2, 6.5], [18, 14, 9.5], "paddle", a))
        els.append(box([6.5, 2, -2], [9.5, 14, 18], "paddle", a))
    return els


def large_water_wheel():
    """A large water wheel turning round y, three blocks across (-16 to 32, the most a model
    may reach): an axle, a hub and sixteen paddles out to the rim, with a rim board across
    each paddle's end."""
    els = [axle(), box([2, 1, 2], [14, 15, 14], "hub")]
    for a in (None, 22.5, 45, -22.5):
        els.append(box([-16, 1, 6.75], [2, 15, 9.25], "paddle", a))
        els.append(box([14, 1, 6.75], [32, 15, 9.25], "paddle", a))
        els.append(box([6.75, 1, -16], [9.25, 15, 2], "paddle", a))
        els.append(box([6.75, 1, 14], [9.25, 15, 32], "paddle", a))
        els.append(box([-16, 0, 4.5], [-14, 16, 11.5], "wheel", a))
        els.append(box([30, 0, 4.5], [32, 16, 11.5], "wheel", a))
        els.append(box([4.5, 0, -16], [11.5, 16, -14], "wheel", a))
        els.append(box([4.5, 0, 30], [11.5, 16, 32], "wheel", a))
    return els


def blank():
    return [box([7.9, 7.9, 7.9], [8.1, 8.1, 8.1], "clear")]


MODELS = {
    "shaft": ("A shaft: an axle along y.", [axle()]),
    "cogwheel": ("A cogwheel: an axle, a wheel and eight teeth round y.", cog(7.5, 4, [0, 45, -45, 90], 2.2, 2.5)),
    "large_cogwheel": ("A large cogwheel: an axle, a wide wheel and sixteen teeth round y.", cog(14.5, 4, [0, 22.5, 45, -22.5, -45, 90, 67.5, 112.5], 2.4, 3)),
    "flywheel": ("A flywheel: an axle, a heavy wheel and its hub round y.", cog(14, 4, [], 2, 3.5)),
    "water_wheel": ("A water wheel: an axle, a hub and eight paddles round y.", water_wheel()),
    "large_water_wheel": ("A large water wheel: an axle, a hub and sixteen paddles round y, three blocks across.", large_water_wheel()),
    "crank": ("A hand crank turning round y.", crank()),
    "crank_block": ("A hand crank, its front to the north.", to_north(crank())),
    "blank": ("Nothing to see: what a part's block shows while its turning model stands in it.", blank()),
}


def limbs():
    """What moves on machines that are plain cubes otherwise (limbs.rs). None turns by itself but the
    whisk; each is placed by its middle (8, 8, 8)."""
    long = 1.9 * 8
    return {
        "arm_turntable": ("A mechanical arm's turntable, on top of its block", [
            box([2, 0, 2], [14, 2, 14], "hub"), box([4, 2, 4], [12, 5, 12], "brass"),
            box([4, 5, 5], [6, 10, 11], "brass"), box([10, 5, 5], [12, 10, 11], "brass"), box([5, 6, 7], [11, 8, 9], "axle")]),
        "arm_link": ("One of a mechanical arm's two long parts, along y", [
            box([6, 8 - long, 6], [10, 8 + long, 10], "brass"), box([5, 6 - long, 5.5], [11, 10 - long, 10.5], "hub"),
            box([5, 6 + long, 5.5], [11, 10 + long, 10.5], "hub")]),
        "arm_claw": ("A mechanical arm's hand, open to below", [
            box([6, 9, 6], [10, 12, 10], "hub"), box([3, 7, 6.5], [13, 9, 9.5], "brass"),
            box([3, 2, 6.5], [5, 7, 9.5], "axle"), box([11, 2, 6.5], [13, 7, 9.5], "axle")]),
        "drill_block": ("A mechanical drill, its head to the north", [
            box([0, 0, 0], [16, 16, 16], "casing"), box([4, 4, -3], [12, 12, 0], "hub"), box([5, 5, -6], [11, 11, -3], "hub"),
            box([6, 6, -9], [10, 10, -6], "hub"), box([7.2, 7.2, -11.5], [8.8, 8.8, -9], "hub")]),
        # (Around the head of the block, which it hides as it turns. Its middle is inside the block, for light.)
        "drill_head": ("A mechanical drill's head, which spins; its point up", [
            box([2.2, 9.6, 2.2], [13.8, 12.6, 13.8], "hub"), box([3.6, 12.6, 3.6], [12.4, 15.6, 12.4], "axle"),
            box([5, 15.6, 5], [11, 18.6, 11], "hub"), box([6.6, 18.6, 6.6], [9.4, 21.6, 9.4], "axle")]),
        "lift_belt": ("A block of the belt an elevator hangs on", [box([4, 0, 7], [12, 16, 9], "belt")]),
        "press_head": ("A mechanical press's head and its rod", [
            box([1, 5, 1], [15, 9, 15], "hub"), box([5.5, 9, 5.5], [10.5, 24, 10.5], "axle")]),
        "mixer_whisk": ("A mechanical mixer's whisk and its rod", [
            box([7, 9, 7], [9, 24, 9], "axle"), box([3, 7, 7], [13, 9, 9], "hub"), box([7, 7, 3], [9, 9, 13], "hub"),
            box([3, 0, 7], [5, 7, 9], "axle"), box([11, 0, 7], [13, 7, 9], "axle"),
            box([7, 0, 3], [9, 7, 5], "axle"), box([7, 0, 11], [9, 7, 13], "axle")]),
        "deployer_hand": ("A deployer's hand and its rod", [
            box([4, 5, 4], [12, 9, 12], "brass"), box([6, 9, 6], [10, 24, 10], "axle"),
            box([4, 2, 4], [6, 5, 12], "hub"), box([10, 2, 4], [12, 5, 12], "hub")]),
    }


def picture(name, base, spread, seed, stripes=None):
    rnd = random.Random(seed)
    img = Image.new("RGBA", (16, 16))
    for y in range(16):
        for x in range(16):
            n = rnd.randint(-spread, spread)
            c = [max(0, min(255, v + n)) for v in base]
            if stripes and stripes(x, y):
                c = [max(0, v - 28) for v in c]
            img.putpixel((x, y), (*c, 255))
    img.save(os.path.join(OUT, f"{name}.png"))


def main():
    os.makedirs(OUT, exist_ok=True)
    for name, (credit, els) in {**MODELS, **limbs()}.items():
        with open(os.path.join(OUT, f"{name}.json"), "w") as f:
            json.dump({"credit": f"Create port (Flint): {credit}", "elements": els}, f, indent=1)
    picture("axle", (150, 152, 158), 8, 1, lambda x, y: y % 4 == 0)
    picture("wheel", (122, 88, 52), 10, 2, lambda x, y: x % 5 == 0)
    picture("tooth", (148, 108, 64), 8, 3, lambda x, y: y in (0, 15) or x in (0, 15))
    picture("hub", (96, 98, 104), 6, 4, lambda x, y: (x + y) % 6 == 0)
    picture("arm", (128, 92, 56), 8, 5, lambda x, y: y % 5 == 0)
    picture("knob", (170, 130, 80), 6, 6, lambda x, y: x in (0, 15))
    picture("paddle", (136, 100, 60), 10, 7, lambda x, y: x % 4 == 0)
    picture("brass", (206, 164, 88), 8, 8, lambda x, y: x in (0, 15) or y % 8 == 0)
    Image.new("RGBA", (16, 16), (0, 0, 0, 0)).save(os.path.join(OUT, "clear.png"))


if __name__ == "__main__":
    main()
