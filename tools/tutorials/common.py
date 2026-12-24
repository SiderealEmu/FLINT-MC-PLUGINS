"""What the scenes of several plugins need."""

import math

import numpy as np

from .scene import OVER, RIGHT, UP, tex, tint

WATER = (63, 118, 228)
CHEST = {"side": "block/barrel_side", "top": "block/barrel_top", "bottom": "block/barrel_bottom"}


def book(scenes):
    """The maker of a file's scenes: it puts them into `scenes`."""

    def scene(name, zoom, look, frames=24, still=None):
        def add(draw):
            scenes[name] = {"zoom": zoom, "look": look, "frames": frames, "draw": draw, **({"still": still} if still else {})}
            return draw

        return add

    return scene


def water(s, x0, z0, x1, z1, y, t, high=0.88):
    """Flowing water, its picture moving with t (once round is a whole picture)."""
    p = tint(tex("block/water_flow")[:16, :16], WATER)
    p = np.roll(p, int(round(t * 16)), axis=1)
    p[..., 3] = 255
    for x in range(x0, x1):
        for z in range(z0, z1):
            s.box((x, y, z), (x + 1, y + high, z + 1), {"side": p, "top": p}, uv={}, alpha=0.62, glow=True)


def bits(s, at, rgb, t, count=7, wide=0.35, high=0.5, size=0.06):
    """Bits flying up from a point and falling again, all through t."""
    for n in range(count):
        a, k = n * 2.4, (t * 2 + n / count) % 1
        x, z = math.cos(a) * wide * k, math.sin(a) * wide * k
        p = np.asarray(at, dtype=float) + (x, high * 4 * k * (1 - k) * (0.6 + 0.4 * (n % 3) / 2), z)
        shade = 0.8 + 0.2 * (n % 2)
        s.box(p - size / 2, p + size / 2, np.full((1, 1, 4), (*[int(c * shade) for c in rgb], 255), np.uint8), uv={}, glow=True)


def plain(*rgb):
    return np.full((1, 1, 4), (*rgb, 255), np.uint8)


def flames(s, at, t, count=6, rgb=((255, 170, 50), (255, 110, 30)), wide=0.35, high=0.5):
    for n in range(count):
        k = (t * 2 + n / count) % 1
        p = np.asarray(at, dtype=float) + (math.cos(n * 2.4) * wide, high * k, math.sin(n * 2.4) * wide)
        size = 0.1 * (1 - k) + 0.03
        s.box(p - size / 2, p + size / 2, plain(*rgb[n % 2]), uv={}, glow=True)


def bar(s, x, y, full, rgb, wide=96, high=9):
    """A bar that is `full` so far (0 to 1), its upper left corner at x and y of the finished picture."""
    p = np.zeros((high, wide, 4), np.uint8)
    p[:] = (18, 19, 27, 255)
    p[1:-1, 1:-1] = (52, 54, 70, 255)
    p[2:-2, 2 : 2 + int((wide - 4) * full)] = (*rgb, 255)
    k = OVER / s.c.zoom
    s.c.fill(s.on(x, y), RIGHT * wide * k, -UP * high * k, p, 1.0, 1.0, True, 4.0)


GRASS = (110, 175, 75)


def meadow(s, x0, z0, x1, z1, y=0.0):
    """A plate of grass, its top at `y`."""
    top = tint(tex("block/grass_block_top"), GRASS)
    s.box((x0, y - 0.3, z0), (x1, y, z1), {"side": np.tile(tex("block/dirt")[:5], (1, max(x1 - x0, z1 - z0), 1)), "top": np.tile(top, (z1 - z0, x1 - x0, 1)), "bottom": None}, uv={}, light=0.85)


def sea(s, lo, hi, t, alpha=0.5, dark=1.0, back=False):
    """A body of water cut out of the sea. With `back` its far sides are painted too, for what is
    under water."""
    lo, hi = np.asarray(lo, dtype=float), np.asarray(hi, dtype=float)
    p = tint(tex("block/water_still")[:16, :16], tuple(int(c * dark) for c in WATER))
    p = np.roll(p, int(round(t * 16)), axis=1)
    p[..., 3] = 255
    size = [int(math.ceil(v)) for v in hi - lo]
    top, south, east = np.tile(p, (size[2], size[0], 1)), np.tile(p, (size[1], size[0], 1)), np.tile(p, (size[1], size[2], 1))
    if back:
        deep = tint(p, (120, 120, 140))
        s.c.quad((lo[0], hi[1], lo[2]), (hi[0] - lo[0], 0, 0), (0, lo[1] - hi[1], 0), np.tile(deep, (size[1], size[0], 1)), 0.7, both=True)
        s.c.quad((lo[0], hi[1], lo[2]), (0, 0, hi[2] - lo[2]), (0, lo[1] - hi[1], 0), np.tile(deep, (size[1], size[2], 1)), 0.6, both=True)
    s.box(lo, hi, {"up": top, "south": south, "east": east, "down": None, "north": None, "west": None}, uv={}, alpha=alpha, glow=True)


def key(s, x, y, name, down):
    """A button to press, in the finished picture at x and y (the middle of its lower edge), lit
    while it is held."""
    s.words(s.on(x, y + (2 if down else 0)), name, (255, 190, 50) if down else (130, 132, 145))


STEVE = "entity/player/wide/steve"
ALEX = "entity/player/wide/alex"
