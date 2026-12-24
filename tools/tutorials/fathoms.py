"""The scenes of the Fathoms tutorials."""

import math

import numpy as np

from .common import STEVE, bits, book, sea, bar
from .scene import between, ease, turn

SCENES = {}
scene = book(SCENES)
AIR = (190, 225, 255)
BELL = {"side": "fathoms:air_bell", "top": "fathoms:air_bell_top"}
OYSTERS = {"side": "fathoms:oyster_bed_side", "top": "fathoms:oyster_bed"}


def ground(s):
    s.floor(-5, -2, 6, 3, y=-1, a="block/sand", b="block/sand")


def diver(s, at, t, tilt=70, facing=90, **more):
    """Somebody swimming, head first."""
    kick = 28 * math.sin(t * 8 * math.pi)
    return s.person(at, STEVE, facing, walk=kick, spin=turn("z", -tilt), over="fathoms:worn_diving", **more)


@scene("fathoms_dive", 26, (0.4, 1.0, 0.5), frames=40, still=ground)
def _(s, t):
    sea(s, (-5, -1, -2), (6, 3.0, 3), 0, 0.2, back=True)
    k = ease(between(t, 0.05, 0.45))
    x, y = -3.4 + 3.8 * k, 1.5 - 1.7 * k
    s.block((1, -1, 0), BELL, glow=True)
    diver(s, (x, y, 0.5), t, 70 + 40 * math.sin(k * math.pi) if t < 0.45 else 20)
    bits(s, (1.5, 0.2, 0.5), AIR, t * 2, 12, 1.1, 0.7, 0.12)
    air = 1 - 0.6 * k if t < 0.5 else 0.4 + 0.6 * between(t, 0.5, 0.75)
    bar(s, 96, 8, air, (110, 190, 255))


@scene("fathoms_pearls", 32, (0.4, 0.6, 0.5), frames=36, still=ground)
def _(s, t):
    sea(s, (-5, -1, -2), (6, 2.4, 3), 0, 0.18, back=True)
    dug = t > 0.5
    for x, z in ((2, 0), (3, 0), (2, 1)):
        if not (dug and (x, z) == (2, 0)):
            s.block((x, -1, z), OYSTERS)
    q = 35 * math.sin(t * 16 * math.pi) if t < 0.5 else 0
    hand = s.person((0.9, -1, 0.5), STEVE, 90, right=50 + q, over="fathoms:worn_diving")
    s.held(hand, "item/iron_shovel", 0.9, 60 - q * 0.6, (0.15, 0.85))
    if t < 0.55:
        bits(s, (2.5, 0.1, 0.5), (219, 207, 163), t * 4, 8, 0.5, 0.4)
    else:
        k = ease(between(t, 0.5, 0.7))
        s.item((2.5, -0.9 + 1.0 * k, 0.5), "fathoms:pearl", 0.8, lift=2)
        bits(s, (2.5, 0.4 * k, 0.5), (255, 255, 255), t * 3, 6, 0.7, 0.3)


@scene("fathoms_scooter", 28, (0.3, 0.8, 0.5), frames=32, still=ground)
def _(s, t):
    sea(s, (-5, -1, -2), (6, 2.8, 3), 0, 0.2, back=True)
    y = 0.4 + 0.12 * math.sin(t * 2 * math.pi)
    hand = diver(s, (0.2, y, 0.5), t, 85, right=165, left=165)
    s.held(hand + (0.35, -0.1, 0), "fathoms:sea_scooter", 1.1, 0, (0.5, 0.5))
    for n in range(10):
        k = (t * 2 + n / 10) % 1
        p = np.array((1.0 - 4.5 * k, y + 0.7 + 0.3 * math.sin(n * 2.4), 0.5 + 0.4 * math.cos(n * 2.4)))
        s.box(p - 0.06, p + 0.06, np.full((1, 1, 4), (*AIR, 255), np.uint8), uv={}, glow=True)
    s.arrow((2.9, y + 0.9, 0.5), (4.4, y + 0.9, 0.5))
    s.click((-3.0, 2.3, 0.5), True)


@scene("fathoms_sonar", 26, (0.4, 0.9, 0.5), frames=36, still=ground)
def _(s, t):
    sea(s, (-5, -1, -2), (6, 3.0, 3), 0, 0.2, back=True)
    hand = s.person((-3, -1, 0.5), STEVE, 90, right=70, over="fathoms:worn_diving")
    s.held(hand, "fathoms:sonar", 0.8, 0, (0.5, 0.7))
    # Something hides behind a rock.
    s.person((3.5, -1, -0.5), "entity/zombie/drowned", 270, right=20)
    for y in (-1, 0, 1):
        for z in (0, 1):
            s.block((2, y, z), {"side": "block/prismarine"})
    k = between(t, 0.2, 0.6)
    if 0 < k < 1:
        for n in range(3):
            r = 6.5 * k - 0.6 * n
            if r > 0:
                s.line(hand + (r, -0.5 * r / 3 - 0.2, 0), hand + (r, 0.5 * r / 3 + 0.2, 0), (110, 230, 255), 0.07)
    if t > 0.55:
        s.frame((3.1, -1, -0.9), (3.9, 0.8, -0.1), (255, 205, 80), 0.06)
    if t < 0.3:
        s.click((-4.3, 2.2, 0.5), 0.12 < t < 0.24)
