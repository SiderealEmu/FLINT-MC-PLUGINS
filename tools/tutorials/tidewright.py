"""The scenes of the Tidewright tutorials."""

import math

import numpy as np

from .common import STEVE, bits, book, key, plain, sea
from .scene import between, ease, turn

SCENES = {}
scene = book(SCENES)
OAK = {"side": "block/oak_planks"}
HELM = {"oak": "tidewright:oak", "brass": "tidewright:brass"}
SCREW = {"blade": "tidewright:blade", "plate": "tidewright:plate", "hole": "tidewright:shaft_hole", "front": "tidewright:screw_front", "brass": "tidewright:brass"}
TANK = {"side": "tidewright:tank", "top": "tidewright:tank_top", "bottom": "tidewright:plate"}
EAST = turn("y", 90)


def hull(s, x=0, sides=True, near=True):
    for i in range(-2, 3):
        for k in range(-1, 2):
            s.block((x + i, -1, k), OAK)
    if sides:
        for i in range(-2, 3):
            for k in (-1, 1) if near else (-1,):
                s.block((x + i, 0, k), OAK)
        for i in (-2, 2):
            s.block((x + i, 0, 0), OAK)


def wheel(s, x, y=0, z=0):
    # Its north looks at who steers, who stands to the west.
    s.mesh((x, y, z), "tidewright", "helm", HELM, turn("y", 90))


def afloat(s, t):
    sea(s, (-6, -1.6, -3), (7, -0.25, 4), t, 0.55)


@scene("tidewright_build", 27, (0.4, 0.45, 0.5), frames=36)
def _(s, t):
    afloat(s, 0)
    hull(s, sides=t > 0.2)
    if t > 0.4:
        wheel(s, 1, 0)
    if t > 0.55:
        s.person((0.3, 0, 0.5), STEVE, 90, right=60 * ease(between(t, 0.6, 0.68)))
        s.click((-1.0, 2.2, 0.5), 0.66 < t < 0.76)
    if t > 0.78:
        s.words(s.on(210, 34), "Cast off", (110, 210, 90))


@scene("tidewright_sail", 21, (0.2, 1.5, 0.5), frames=32)
def _(s, t):
    afloat(s, -t * 2 % 1)
    hull(s)
    wheel(s, 1, 0)
    row = 22 * math.sin(t * 4 * math.pi)
    for x in (-1, 0):
        s.mesh((x, 0, 2), "tidewright", "oar", HELM, turn("y", 180 + row))
    for y in range(4):
        s.box((-1.12, y, 0.38), (-0.88, y + 1, 0.62), "block/oak_log")
    for y in (2, 3):
        for z in (-1, 0, 1):
            s.block((-1, y, z), {"side": "tidewright:canvas"})
    s.person((0.3, 0, 0.5), STEVE, 90, right=60, left=60)
    s.arrow((3.4, 0.9, 0.5), (4.9, 0.9, 0.5))


def glass(s, at):
    s.block(at, {"side": "block/glass"})


@scene("tidewright_dive", 20, (0.4, 0.2, 0.5), frames=40)
def _(s, t):
    down = 2.2 * (ease(between(t, 0.1, 0.45)) - ease(between(t, 0.6, 0.95)))
    y = 1 - down
    sea(s, (-6, -2.9, -3), (7, 2.2, 4), 0, 0.24, back=True)
    for i in range(-2, 3):
        for k in range(-1, 2):
            s.block((i, y - 1, k), {"side": "tidewright:plating"})
    for i in range(-2, 3):
        s.block((i, y, -1), {"side": "tidewright:plating"})
    s.block((-2, y, 0), TANK)
    s.block((-1, y, 0), TANK)
    s.block((-2, y, 1), {"side": "tidewright:plating"})
    s.block((-2, y + 1, 0), {"side": "tidewright:plating"})
    wheel(s, 1, y)
    s.person((0.35, y, 0.5), STEVE, 90, right=60, left=60, size=0.95)
    for i in (-1, 0, 1, 2):
        glass(s, (i, y, 1))
        glass(s, (i, y + 1, 0))
    glass(s, (2, y, 0))
    if 0.05 < t < 0.5:
        bits(s, (-1.5, y + 2.1, 0.5), (190, 225, 255), t * 3, 8, 0.5, 0.9, 0.12)
    key(s, 250, 50, "Sprint", 0.08 < t < 0.47)
    key(s, 250, 80, "Jump", 0.58 < t < 0.95)


@scene("tidewright_screw", 28, (-0.4, 0.55, 0.5), frames=32)
def _(s, t):
    sea(s, (-6, -1.6, -3), (5, -0.25, 4), 0, 0.5)
    for i in range(-2, 3):
        for k in range(-1, 1):
            s.block((i, -1, k), OAK)
        s.block((i, 0, -1), OAK)
    s.block((2, 0, 0), OAK)
    s.block((-2, 0, 0), {"side": "tidewright:shaft_hole"})
    # The shaft goes into the back of the screw, below the water line.
    s.mesh((-3, 0, 0), "tidewright", "screw_blades", SCREW, EAST @ turn("z", 360 * t))
    for x in (-1, 0):
        s.model((x, 0, 0), "shaft", "x", 180 * t)
    s.block((1, 0, 0), {"side": "create:motor_side", "front": "create:motor_front"}, "west")
    for n in range(8):
        k = (t * 2 + n / 8) % 1
        p = np.array((-3.0 - 2.4 * k, -0.2 + 0.25 * math.sin(n * 2.4), 0.5 + 0.4 * math.cos(n * 2.4)))
        s.box(p - 0.06, p + 0.06, plain(190, 225, 255), uv={}, glow=True)
    s.arrow((2.0, 1.9, 0.5), (3.6, 1.9, 0.5))
