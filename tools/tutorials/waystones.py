"""The scenes of the Waystones tutorials."""

import numpy as np

from .common import STEVE, bits, book, meadow
from .scene import between, ease

SCENES = {}
scene = book(SCENES)
GLOW = (190, 110, 240)


def waystone(s, x, style="stone", glow=False):
    s.block((x, 0, 0), {"side": f"waystones:{style}_foot", "top": f"waystones:{style}_cap"})
    s.block((x, 1, 0), {"side": f"waystones:{style}_head", "top": f"waystones:{style}_cap"}, glow=glow)


@scene("waystones_touch", 38, (0.2, 1.15, 0.5), frames=36, still=lambda s: meadow(s, -4, -1, 4, 2))
def _(s, t):
    go = ease(between(t, 0.0, 0.3))
    waystone(s, 1, glow=t > 0.45)
    reach = 70 * (ease(between(t, 0.32, 0.42)) - ease(between(t, 0.55, 0.65)))
    s.person((-2.4 + 2.4 * go, 0, 0.5), STEVE, 90, walk=0 if t > 0.3 else 30 * np.sin(t * 60), right=reach)
    if t < 0.62:
        s.click((0.5, 2.2, 0.5), 0.4 < t < 0.5)
    if 0.42 < t < 0.95:
        bits(s, (1.5, 1.6, 0.5), GLOW, t * 2, 10, 0.9, 0.5, 0.08)
    if t > 0.5:
        s.words((1.5, 2.25, 0.5), "Home", (255, 205, 80))


def two_places(s):
    meadow(s, -4, -1, -1, 2)
    s.floor(1, -1, 4, 2, a="block/sand", b="block/sandstone_top")


@scene("waystones_travel", 31, (0.0, 1.3, 0.5), frames=40, still=two_places)
def _(s, t):
    waystone(s, -2, glow=0.15 < t < 0.45)
    waystone(s, 3, "deepslate", glow=0.4 < t < 0.7)
    s.words((-1.5, 2.2, 0.5), "Home", (255, 205, 80))
    s.words((3.5, 2.2, 0.5), "Mine", (255, 205, 80))
    if t < 0.42:
        s.person((-3, 0, 0.5), STEVE, 90, right=70 * ease(between(t, 0.05, 0.15)), alpha=1 if t < 0.36 else 0.5)
        if t > 0.25:
            bits(s, (-3, 0.9, 0.5), GLOW, t * 3, 14, 0.9, 0.8, 0.09)
    else:
        s.person((2.2, 0, 0.5), STEVE, 0, alpha=1 if t > 0.48 else 0.5)
        if t < 0.62:
            bits(s, (2.2, 0.9, 0.5), GLOW, t * 3, 14, 0.9, 0.8, 0.09)
    if 0.25 < t < 0.5:
        s.arrow((-1.6 + 0.2, 1.5, 1.0), (1.4, 1.5, 1.0), GLOW)
    if t < 0.25:
        s.click((-3.6, 2.0, 0.5), 0.12 < t < 0.2)
