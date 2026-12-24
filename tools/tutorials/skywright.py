"""The scenes of the Skywright tutorials."""

import math

import numpy as np

from .common import STEVE, book, flames, key, meadow, plain
from .scene import between, ease, turn

SCENES = {}
scene = book(SCENES)
HELM = {"side": "skywright:helm_side", "top": "skywright:helm_top", "front": "skywright:helm_front"}
EMBER = {"side": "skywright:ember_box_side", "top": "skywright:ember_box_top"}
ENGINE = {"side": "skywright:engine_side", "top": "skywright:engine_top", "front": "skywright:engine_front"}
SCREW = {"side": "skywright:airscrew_side", "blade": "skywright:airscrew_blade", "boss": "skywright:airscrew_boss"}


def ship(s, y, parts=5, turned=0.0, engine=False, lit=False, x=0.0, driver=True, t=0.0, bow=1):
    """A small airship with its deck at y: five long, three wide. `bow`: 1 is east, -1 west."""
    for i in range(-2, 3):
        for k in range(-1, 2):
            s.block((x + i, y, k), {"side": "block/oak_planks"})
    if parts > 1:
        s.block((x + bow, y + 1, 0), HELM, "west" if bow > 0 else "east")
    if parts > 2:
        s.block((x - bow, y + 1, 0), EMBER)
        if lit:
            flames(s, (x - bow + 0.5, y + 2, 0.5), t, 8)
    if parts > 3:
        for i in (-2, 2):
            for k in (-1, 1):
                s.box((x + i + 0.38, y + 1, k + 0.38), (x + i + 0.62, y + 3, k + 0.62), "block/oak_planks")
    if parts > 4:
        for i in range(-2, 3):
            for k in range(-1, 2):
                for h in range(2):
                    if h == 1 or i in (-2, 2) or k != 0:
                        s.block((x + i, y + 3 + h, k), {"side": "skywright:sailcloth"})
    if engine:
        s.block((x - 2 * bow, y + 1, 0), ENGINE, "south")
        # The blades point astern.
        astern = turn("y", 90 * bow)
        s.mesh((x - 3 * bow, y, 0), "skywright", "airscrew_body", SCREW, astern)
        s.mesh((x - 3 * bow, y, 0), "skywright", "airscrew_blades", SCREW, astern @ turn("z", turned))
    if driver and parts > 1:
        s.person((x + 0.5, y + 1, 0.5), STEVE, 90 * bow, right=60, left=60)


@scene("skywright_build", 21, (0.4, 2.35, 0.5), frames=40, still=lambda s: meadow(s, -5, -2, 6, 3))
def _(s, t):
    ship(s, 0, min(int(t * 7) + 1, 5), driver=False)


@scene("skywright_lift", 16, (0.4, 3.9, 0.5), frames=40, still=lambda s: meadow(s, -6, -2, 7, 3))
def _(s, t):
    up = 2.3 * (ease(between(t, 0.35, 0.65)) - ease(between(t, 0.85, 1.0)))
    ship(s, up, lit=0.2 < t < 0.9, driver=t > 0.25, t=t * 2)
    if t < 0.25:
        s.person((0.2, 1, 0.5), STEVE, 270, right=70 * ease(between(t, 0.03, 0.1)))
        s.click((-3.6, 1.6, 1), 0.1 < t < 0.2, "item/coal")
    else:
        key(s, 250, 44, "Jump", t < 0.65)
        key(s, 250, 74, "Sprint", t > 0.83)


def cloud(s, x, y, z, long=2.5):
    s.box((x, y, z), (x + long, y + 0.5, z + 1.2), plain(225, 228, 238), uv={}, glow=False)
    s.box((x + 0.5, y + 0.4, z + 0.1), (x + long - 0.7, y + 0.9, z + 1.0), plain(225, 228, 238), uv={})


@scene("skywright_fly", 19, (-0.1, 2.3, 0.5), frames=32)
def _(s, t):
    for n, (y, z) in enumerate(((-1.6, 3), (3.6, -5), (-0.6, -5), (4.9, -6))):
        u = (t + n * 0.27) % 1
        cloud(s, -14 + 27 * u, y, z)
    ship(s, 0.12 * math.sin(t * 2 * math.pi), engine=True, lit=True, turned=360 * t, t=t, bow=-1)
    s.arrow((-2.6, 1.5, 0.5), (-4.3, 1.5, 0.5))
