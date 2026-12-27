"""Draws small scenes of blocks, items and turning parts as looping animations, for the
tutorials of the Guide. No game runs for it: a scene is boxes and flat pictures in blocks'
measures (x east, y up, z south), seen from above the south-east corner without perspective.

A scene is a function `draw(s, t)` that puts things into `s` for the time `t` (0 to 1, where 1 is
0 again, so that the animation has no seam)."""

import functools
import json
import math
import os

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.join(HERE, "..", "..", "plugins")
# The game's own pictures, out of the Java client (see gen_tutorials.py).
VANILLA = os.environ.get("VANILLA_ASSETS", "/tmp/w/vanilla/assets/minecraft/textures")

W, H = 288, 144
OVER = 2  # Drawn so much larger, then made smaller, for smooth edges.
YAW, PITCH = math.radians(32), math.radians(28)
RIGHT = np.array([math.cos(YAW), 0, -math.sin(YAW)])
BACK = np.array([math.sin(YAW) * math.cos(PITCH), math.sin(PITCH), math.cos(YAW) * math.cos(PITCH)])  # towards the eye
UP = np.cross(BACK, RIGHT)
PAPER = (28, 29, 40)

AXES = {"x": 0, "y": 1, "z": 2}


@functools.lru_cache(None)
def tex(name):
    """A picture by name: `create:millstone_side` is one of a plugin's, others are the game's."""
    if ":" in name:
        plugin, file = name.split(":")
        path = os.path.join(ROOT, plugin, "assets", file + ".png")
    else:
        path = os.path.join(VANILLA, name + ".png")
    img = Image.open(path).convert("RGBA")
    if img.height > img.width and img.height % img.width == 0 and "entity" not in name:
        img = img.crop((0, 0, img.width, img.width))  # The first of an animation.
    return np.asarray(img, dtype=np.uint8)


def tint(picture, rgb):
    out = picture.astype(np.float32)
    out[..., :3] *= np.array(rgb) / 255
    return out.astype(np.uint8)


def turn(axis, degrees):
    a = math.radians(degrees)
    c, s = math.cos(a), math.sin(a)
    return np.array({"x": [[1, 0, 0], [0, c, -s], [0, s, c]], "y": [[c, 0, s], [0, 1, 0], [-s, 0, c]], "z": [[c, -s, 0], [s, c, 0], [0, 0, 1]]}[axis])


# How a model that turns round y lies when it turns round another axis.
LIE = {"y": np.eye(3), "x": turn("z", -90), "z": turn("x", 90)}

# Each face of a box: the corner its picture starts at (upper left), and where right and down go,
# as numbers of the box's from (0) and to (1), and which sides those are.
FACES = {
    "up": ((0, 1, 0), (1, 0, 0), (0, 0, 1)),
    "down": ((0, 0, 1), (1, 0, 0), (0, 0, -1)),
    "south": ((0, 1, 1), (1, 0, 0), (0, -1, 0)),
    "north": ((1, 1, 0), (-1, 0, 0), (0, -1, 0)),
    "east": ((1, 1, 1), (0, 0, -1), (0, -1, 0)),
    "west": ((0, 1, 0), (0, 0, 1), (0, -1, 0)),
}


class Canvas:
    def __init__(self, zoom, look, size=(W, H)):
        self.w, self.h = size[0] * OVER, size[1] * OVER
        self.zoom, self.look = zoom * OVER, np.array(look, dtype=float)
        self.rgb = np.empty((self.h, self.w, 3), np.uint8)
        shade = np.linspace(1.35, 0.75, self.h)[:, None, None]
        self.rgb[:] = np.clip(np.array(PAPER)[None, None] * shade, 0, 255)
        self.z = np.full((self.h, self.w), -1e9, np.float32)
        self.glass = []

    def copy(self):
        c = object.__new__(Canvas)
        c.__dict__.update(self.__dict__)
        c.rgb, c.z, c.glass = self.rgb.copy(), self.z.copy(), []
        return c

    def at(self, p):
        d = np.asarray(p, dtype=float) - self.look
        return np.array([self.w / 2 + d @ RIGHT * self.zoom, self.h / 2 - d @ UP * self.zoom])

    def quad(self, corner, right, down, picture, light=1.0, alpha=1.0, both=False, glow=False, lift=0.0):
        """A flat picture: its upper left corner in the world, and its two edges."""
        corner, right, down = (np.asarray(v, dtype=float) for v in (corner, right, down))
        facing = np.cross(down, right) @ BACK
        if facing <= 1e-9 and not both:
            return
        if alpha < 1 and picture is not None:
            self.glass.append((corner, right, down, picture, light, alpha, glow, lift))
            return
        self.fill(corner, right, down, picture, light, alpha, glow, lift)

    def fill(self, corner, right, down, picture, light, alpha, glow, lift):
        o, r, d = self.at(corner), None, None
        r, d = self.at(corner + right) - o, self.at(corner + down) - o
        det = r[0] * d[1] - r[1] * d[0]
        if abs(det) < 1e-6:
            return
        ends = np.array([o, o + r, o + d, o + r + d])
        x0, y0 = np.maximum(np.floor(ends.min(0)).astype(int), 0)
        x1, y1 = np.ceil(ends.max(0)).astype(int) + 1
        x1, y1 = min(x1, self.w), min(y1, self.h)
        if x0 >= x1 or y0 >= y1:
            return
        xs, ys = np.meshgrid(np.arange(x0, x1) + 0.5 - o[0], np.arange(y0, y1) + 0.5 - o[1])
        u, v = (xs * d[1] - ys * d[0]) / det, (ys * r[0] - xs * r[1]) / det
        z0 = (corner - self.look) @ BACK + lift
        z = z0 + u * (right @ BACK) + v * (down @ BACK)
        there = (u >= 0) & (u < 1) & (v >= 0) & (v < 1)
        old = self.z[y0:y1, x0:x1]
        there &= z > old + 1e-4
        if not there.any():
            return
        ph, pw = picture.shape[:2]
        colour = picture[np.clip((v * ph).astype(int), 0, ph - 1), np.clip((u * pw).astype(int), 0, pw - 1)]
        there &= colour[..., 3] > 25
        a = (colour[..., 3:4][there] / 255.0) * alpha
        rgb = np.clip(colour[..., :3][there] * light, 0, 255)
        part = self.rgb[y0:y1, x0:x1]
        part[there] = rgb * a + part[there] * (1 - a)
        if alpha >= 1:
            old[there] = z[there]

    def finish(self):
        # What lets light through, the furthest first.
        for g in sorted(self.glass, key=lambda g: (g[0] + (g[1] + g[2]) / 2) @ BACK):
            self.fill(*g)
        self.glass = []
        return Image.fromarray(self.rgb).resize((self.w // OVER, self.h // OVER), Image.BOX)


def light_of(normal):
    n = normal / np.linalg.norm(normal)
    return 0.55 + 0.45 * max(n[1], 0) + 0.27 * max(n[2], 0) + 0.08 * max(n[0], 0) - 0.05 * max(-n[1], 0)


class Scene:
    def __init__(self, canvas, still):
        self.c, self.still = canvas, still

    def box(self, lo, hi, pictures, uv=None, spin=None, pivot=(0, 0, 0), alpha=1.0, glow=False, light=1.0, lift=0.0):
        """A box between two points. `pictures`: one for all faces, or by face (`side`, `end` for
        what is not named). `spin`: a matrix that turns it round `pivot`."""
        lo, hi, pivot = (np.asarray(v, dtype=float) for v in (lo, hi, pivot))
        size = hi - lo
        for face, (start, right, down) in FACES.items():
            p = pictures
            if isinstance(pictures, dict):
                p = pictures.get(face, pictures.get("top" if face == "up" else "bottom" if face == "down" else "side", pictures.get("side")))
            if p is None:
                continue
            if isinstance(p, str):
                p = tex(p)
            part = uv.get(face) if uv else None
            r, d = np.array(right) * size, np.array(down) * size
            if part is None:
                # As a block's picture lies: a smaller box shows the part it covers.
                w, h = abs(r).sum(), abs(d).sum()
                if w <= 1 and h <= 1 and uv is None and (w < 1 or h < 1):
                    part = (0, 0, 16 * w, 16 * h)
            if part is not None:
                k = p.shape[1] / 16
                a, b, c, e = (int(round(v * k)) for v in part)
                p = p[b:max(e, b + 1), a:max(c, a + 1)]
            corner = lo + np.array(start) * size
            normal = np.cross(np.array(down), np.array(right)).astype(float)
            if spin is not None:
                corner = spin @ (corner - pivot) + pivot
                r, d, normal = spin @ r, spin @ d, spin @ normal
            self.c.quad(corner, r, d, p, 1.0 if glow else light_of(normal) * light, alpha, lift=lift)

    def block(self, at, pictures, facing=None, **more):
        """A whole block. `facing`: the side its `front` picture is on; the opposite one has `back`."""
        at = np.asarray(at, dtype=float)
        if facing:
            other = {"up": "down", "down": "up", "north": "south", "south": "north", "east": "west", "west": "east"}[facing]
            pictures = {**pictures, facing: pictures["front"], other: pictures.get("back", pictures.get("side"))}
        self.box(at, at + 1, pictures, uv={}, **more)

    def model(self, at, name, axis="y", angle=0.0, plugin="create", pictures=None):
        """One of a plugin's models that turn round y (assets/models), lying along an axis."""
        at = np.asarray(at, dtype=float)
        middle = at + 0.5
        whole = LIE[axis] @ turn("y", angle)
        for e in load_model(plugin, name)["elements"]:
            lo, hi = np.array(e["from"]) / 16, np.array(e["to"]) / 16
            spin, own = whole, e.get("rotation")
            if own:
                spin = whole @ turn(own["axis"], own["angle"])
            named = {f: tex(f"{plugin}:models/{v['texture'][1:]}") for f, v in e["faces"].items()}
            uv = {f: v["uv"] for f, v in e["faces"].items()}
            self.box(at + lo, at + hi, {**dict.fromkeys(FACES), **named}, uv=uv, spin=spin, pivot=middle)

    def mesh(self, at, plugin, file, pictures, spin=None, pivot=(0.5, 0.5, 0.5)):
        """A plugin's own model as it lies in its assets. `pictures`: which picture is behind each
        of its names. `spin` turns it round `pivot` (in the block)."""
        at, pivot = np.asarray(at, dtype=float), np.asarray(pivot, dtype=float)
        for e in load_mesh(plugin, file)["elements"]:
            lo, hi = np.array(e["from"]) / 16, np.array(e["to"]) / 16
            named = {f: tex(pictures[v["texture"][1:]]) for f, v in e["faces"].items()}
            uv = {f: v["uv"] for f, v in e["faces"].items()}
            own, around, whole = e.get("rotation"), pivot, spin
            if own:
                around = np.array(own["origin"]) / 16
                whole = turn(own["axis"], own["angle"])
                if spin is not None:
                    moved = spin @ (around - pivot) + pivot
                    lo, hi, around, whole = lo + moved - around, hi + moved - around, moved, spin @ whole
            self.box(at + lo, at + hi, {**dict.fromkeys(FACES), **named}, uv=uv, spin=whole, pivot=at + around)

    def person(self, at, skin="entity/player/wide/steve", facing=0.0, walk=0.0, right=0.0, left=0.0, head=0.0, size=1.0, spin=None, crouch=False, alpha=1.0, over=None, sit=False):
        """Somebody 1.8 blocks tall, `at` between the feet. `facing`: degrees, 0 looks south and 90
        east. `walk`: how far the legs swing, `right` and `left` how far the arms are up (degrees).
        `over`: a second picture on top (clothes). Returns where the right hand is."""
        at = np.asarray(at, dtype=float)
        px = 1.8 / 32 * size
        whole = turn("y", facing) if spin is None else spin @ turn("y", facing)
        middle = np.array([0, 16 * px, 0]) if spin is not None else np.zeros(3)
        bow = 25 if crouch else 0

        def limb(lo, hi, joint, angle, u, v, w, h, d, lean=True):
            lo, hi, joint = (np.array(p, dtype=float) * px for p in (lo, hi, joint))
            m = turn("x", angle)
            shift = np.zeros(3)
            if bow and lean:  # Bent over from the hips.
                hip = np.array([0, 12 * px, 0])
                shift = turn("x", bow) @ (joint - hip) + hip - joint - (0, 2 * px, 0)
            centre = whole @ (joint + shift - middle) + middle + at
            move = centre - joint
            faces = {"up": (u + d, v, w, d), "down": (u + d + w, v, w, d), "west": (u, v + d, d, h), "south": (u + d, v + d, w, h), "east": (u + d + w, v + d, d, h), "north": (u + 2 * d + w, v + d, w, h)}
            for k, picture in enumerate((skin, over)):
                if picture is None:
                    continue
                p = tex(picture) if isinstance(picture, str) else picture
                uv = {f: (a / 4, b / 4, (a + c) / 4, (b + e) / 4) for f, (a, b, c, e) in faces.items()}
                fat = 0.25 * px * k
                self.box(lo + move - fat, hi + move + fat, p, uv=uv, spin=whole @ m, pivot=centre, alpha=alpha)
            return centre, whole @ m

        limb((-4, 24, -4), (4, 32, 4), (0, 24, 0), head, 0, 0, 8, 8, 8)
        limb((-4, 12, -2), (4, 24, 2), (0, 12, 0), bow, 16, 16, 8, 12, 4)
        shoulder, arm = limb((-8, 12, -2), (-4, 24, 2), (-6, 22, 0), -right, 40, 16, 4, 12, 4)
        limb((4, 12, -2), (8, 24, 2), (6, 22, 0), -left, 40, 16, 4, 12, 4)
        up = 80 if sit else 0
        limb((-4, 0, -2), (0, 12, 2), (-2, 12, 0), -up + walk, 0, 16, 4, 12, 4, False)
        limb((0, 0, -2), (4, 12, 2), (2, 12, 0), -up - walk, 0, 16, 4, 12, 4, False)
        return shoulder + arm @ np.array([0, -9.5 * px, 0])

    def held(self, hand, name, size=0.8, roll=0.0, grip=(0.2, 0.8), mirrored=False, alpha=1.0, lift=0.5):
        """An item in a hand: its picture towards the eye, turned by `roll` degrees round the point
        where it is held (in parts of the picture)."""
        p = tex(name)
        if mirrored:
            p, grip = p[:, ::-1], (1 - grip[0], grip[1])
        a = math.radians(roll)
        r = (RIGHT * math.cos(a) - UP * math.sin(a)) * size
        d = (-RIGHT * math.sin(a) - UP * math.cos(a)) * size
        self.c.quad(np.asarray(hand, dtype=float) - r * grip[0] - d * grip[1], r, d, p, 1.0, alpha, both=True, lift=lift)

    def on(self, x, y):
        """The point in the plane of the eye's aim at a place of the finished picture (288 by 144)."""
        k = OVER / self.c.zoom
        return self.c.look + RIGHT * (x - W / 2) * k - UP * (y - H / 2) * k

    def words(self, at, text, rgb=(225, 228, 238), dx=0.0, dy=0.0, size=2.0):
        """Words in the game's letters on a dark plate, `at` in the middle of its lower edge."""
        font = letters()
        shown = [font[ord(c)] for c in text]
        wide = sum(g.shape[1] + 1 for g in shown) + 5
        p = np.zeros((13, wide, 4), np.uint8)
        p[:] = (18, 19, 27, 255)
        x = 3
        for g in shown:
            p[3 : 3 + g.shape[0], x : x + g.shape[1]][g] = (*rgb, 255)
            x += g.shape[1] + 1
        k = OVER / self.c.zoom
        corner = np.asarray(at, dtype=float) + RIGHT * (dx - wide * size / 2) * k + UP * (13 * size - dy) * k
        self.c.fill(corner, RIGHT * wide * size * k, -UP * 13 * size * k, p, 1.0, 1.0, True, 5.0)

    def item(self, at, name, size=0.5, flat=False, turned=0.0, lift=0.05, alpha=1.0, light=1.0):
        """An item's picture: standing towards the eye with `at` in the middle of its lower edge,
        or lying `flat` with `at` in its middle."""
        p = tex(name) if isinstance(name, str) else name
        at = np.asarray(at, dtype=float)
        if flat:
            m = turn("y", turned)
            r, d = m @ np.array([size, 0, 0]), m @ np.array([0, 0, size])
            for layer in range(3):  # Some thickness.
                self.c.quad(at - r / 2 - d / 2 + np.array([0, 0.015 + 0.02 * layer, 0]), r, d, p, (0.6, 0.75, 1.05)[layer] * light, alpha, both=True, lift=0.002)
        else:
            r, d = RIGHT * size, -UP * size
            self.c.quad(at - r / 2 - d, r, d, p, light, alpha, both=True, lift=lift)

    def cube_item(self, at, pictures, size=0.3, turned=0.0):
        """A block as an item, `at` in the middle of its lower side."""
        at = np.asarray(at, dtype=float)
        half = np.array([size / 2, 0, size / 2])
        self.box(at - half, at + half + np.array([0, size, 0]), pictures, uv={}, spin=turn("y", turned), pivot=at)

    def floor(self, x0, z0, x1, z1, y=0.0, a="block/smooth_stone", b="block/polished_andesite"):
        """The checkered plate a scene stands on, its top at `y`."""
        pa, pb = tex(a), tex(b)
        for x in range(x0, x1):
            for z in range(z0, z1):
                sides = {f: (pa if (x + z) % 2 else pb) for f in FACES}
                sides["down"] = None
                if z + 1 < z1:
                    sides["south"] = None
                if x + 1 < x1:
                    sides["east"] = None
                self.box((x, y - 0.3, z), (x + 1, y, z + 1), sides, uv={f: (0, 0, 16, 5) if f not in ("up", "down") else (0, 0, 16, 16) for f in FACES}, light=0.62)

    def line(self, a, b, rgb, wide=0.05, lift=3.0):
        """A line that is seen through everything."""
        a, b = np.asarray(a, dtype=float), np.asarray(b, dtype=float)
        pa, pb = self.c.at(a), self.c.at(b)
        along = pb - pa
        n = np.linalg.norm(along)
        if n < 1e-6:
            return
        across = np.array([-along[1], along[0]]) / n * wide * self.c.zoom
        # Back into the world, on the plane that faces the eye.
        side = RIGHT * across[0] / self.c.zoom - UP * across[1] / self.c.zoom
        self.c.fill(a - side / 2, b - a, side, np.full((1, 1, 4), (*rgb, 255), np.uint8), 1.0, 1.0, True, lift)

    def frame(self, lo, hi, rgb=(120, 200, 255), wide=0.05):
        """The edges of a box, over everything: what a step is about."""
        lo, hi = np.asarray(lo, dtype=float), np.asarray(hi, dtype=float)
        for axis in range(3):
            for i in (0, 1):
                for j in (0, 1):
                    p, q = lo.copy(), lo.copy()
                    others = [n for n in range(3) if n != axis]
                    p[others[0]] = q[others[0]] = (lo, hi)[i][others[0]]
                    p[others[1]] = q[others[1]] = (lo, hi)[j][others[1]]
                    q[axis] = hi[axis]
                    self.line(p, q, rgb, wide)

    def arrow(self, a, b, rgb=(255, 205, 80), wide=0.09, head=0.24):
        """A flat arrow from a to b, over everything."""
        a, b = np.asarray(a, dtype=float), np.asarray(b, dtype=float)
        self.line(a, b, rgb, wide)
        flat = self.c.at(b) - self.c.at(a)
        flat = flat / (np.linalg.norm(flat) or 1)
        for sign in (1, -1):
            c, s = math.cos(math.radians(145)), math.sin(math.radians(145)) * sign
            x, y = flat[0] * c - flat[1] * s, flat[0] * s + flat[1] * c
            self.line(b, b + (RIGHT * x - UP * y) * head, rgb, wide)

    def ring(self, at, axis, radius, t, clockwise=True, rgb=(255, 205, 80), wide=0.07):
        """A bent arrow round an axis: which way a part turns."""
        at = np.asarray(at, dtype=float)
        sign = 1 if clockwise else -1
        points = [at + LIE[axis] @ turn("y", sign * (200 * k / 10) + 200) @ np.array([radius, 0, 0]) for k in range(11)]
        for p, q in zip(points[:-1], points[1:]):
            self.line(p, q, rgb, wide)
        self.arrow(points[-2], points[-1], rgb, wide, 0.2)

    def sprite(self, at, art, colours, size=1.0, dx=0.0, dy=0.0):
        """Small pixel art over everything, its upper left corner at a point of the world moved by
        pixels of the finished picture."""
        rows = art.strip("\n").split("\n")
        p = np.zeros((len(rows), max(map(len, rows)), 4), np.uint8)
        for y, row in enumerate(rows):
            for x, c in enumerate(row):
                if c in colours:
                    p[y, x] = (*colours[c], 255)
        px = OVER / self.c.zoom * size
        corner = np.asarray(at, dtype=float) + RIGHT * dx * OVER / self.c.zoom - UP * dy * OVER / self.c.zoom
        self.c.fill(corner, RIGHT * px * p.shape[1], -UP * px * p.shape[0], p, 1.0, 1.0, True, 4.0)

    def click(self, at, down, held=None, left=False):
        """A mouse with the button to press lit, and the item to press it with."""
        press = "g" if down else "w"
        a, b = (press, "w") if left else ("w", press)
        art = f"""
..kkkkkkkkk..
.k{a*4}k{b*4}k.
k{a*5}k{b*5}k
k{a*5}k{b*5}k
k{a*5}k{b*5}k
k{a*5}k{b*5}k
kkkkkkkkkkkkk
kwwwwwwwwwwwk
kwwwwwwwwwwwk
kwwwwwwwwwwwk
kwwwwwwwwwwwk
.kwwwwwwwwwk.
..kkkkkkkkk..
"""
        self.sprite(at, art, {"k": (25, 26, 36), "w": (225, 228, 238), "g": (255, 190, 50)}, 1.5, 6, -10 + (2 if down else 0))
        if held:
            p = tex(held)
            px = 24 * OVER / self.c.zoom
            corner = np.asarray(at, dtype=float) + RIGHT * 28 * OVER / self.c.zoom + UP * 12 * OVER / self.c.zoom
            self.c.fill(corner, RIGHT * px, -UP * px, p, 1.0, 1.0, True, 4.0)


@functools.lru_cache(None)
def load_model(plugin, name):
    return json.load(open(os.path.join(ROOT, plugin, "assets", "models", name + ".json")))


@functools.lru_cache(None)
def load_mesh(plugin, name):
    return json.load(open(os.path.join(ROOT, plugin, "assets", name + ".json")))


@functools.lru_cache(None)
def letters():
    """The game's letters: for each of the first 128 which dots are set."""
    sheet = np.asarray(Image.open(os.path.join(VANILLA, "font", "ascii.png")).convert("RGBA"))[..., 3] > 128
    out = {32: np.zeros((8, 3), bool)}
    for n in range(33, 128):
        g = sheet[n // 16 * 8 : n // 16 * 8 + 8, n % 16 * 8 : n % 16 * 8 + 8]
        used = np.nonzero(g.any(0))[0]
        if len(used):
            out[n] = g[:, : used[-1] + 1]
    return out


# Handy ways of moving.

def ease(t):
    t = min(max(t, 0.0), 1.0)
    return t * t * (3 - 2 * t)


def between(t, a, b):
    """How far t is on its way from a to b, 0 to 1."""
    return min(max((t - a) / (b - a), 0.0), 1.0)


def path(points, t):
    """A point on a way, given as [(time, point), ...]."""
    for (a, p), (b, q) in zip(points[:-1], points[1:]):
        if t <= b:
            k = between(t, a, b)
            return np.array(p, dtype=float) * (1 - k) + np.array(q, dtype=float) * k
    return np.array(points[-1][1], dtype=float)
