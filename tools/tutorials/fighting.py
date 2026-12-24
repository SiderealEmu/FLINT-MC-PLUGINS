"""The scenes of the tutorials of Armsmaster and Skills."""

import math

import numpy as np

from .common import STEVE, bar, bits, book, key, meadow
from .scene import RIGHT, UP, between, ease, path, tex, tint, turn

SCENES = {}
scene = book(SCENES)
ZOMBIE = "entity/zombie/zombie"
SWORD = "armsmaster:iron_claymore"


def zombie(s, x, z=0.5, back=0.0, hurt=False, tip=0.0):
    skin = ZOMBIE
    if hurt:
        skin = tint(tex(ZOMBIE), (255, 110, 100))
    s.person((x + back, 0, z), skin, 270, right=80, left=80, spin=turn("z", -tip) if tip else None)


def swing(s, a, b, k, rgb=(255, 205, 80), at=(0.0, 1.2, 0.5), r=1.7):
    """The way a blade went: a bent band that fades in behind it. Angles as on a clock face to the eye."""
    points = []
    for n in range(9):
        q = math.radians(a + (b - a) * k * n / 8)
        points.append(np.array(at) + RIGHT * math.cos(q) * r + UP * math.sin(q) * r)
    for n, (p, q) in enumerate(zip(points[:-1], points[1:])):
        s.line(p, q, rgb, 0.03 + 0.012 * n)


@scene("armsmaster_combo", 36, (0.6, 1.3, 0.5), frames=40, still=lambda s: meadow(s, -3, -1, 5, 2))
def _(s, t):
    blow = min(int(t * 4), 3)
    k = between(t * 4 - blow, 0.15, 0.5)
    a, b = ((120, -30), (-60, 70), (150, -60), (90, 90))[blow]
    q = a + (b - a) * ease(k)
    struck = blow < 3 and 0.3 < t * 4 - blow < 0.7
    away = ease(between(t, 0.6, 0.72)) * 1.6 if t > 0.5 else 0
    if t < 0.97:
        zombie(s, 1.5, 0.5, 0.12 * struck + away, struck, 70 * between(t, 0.62, 0.74))
    hand = s.person((-0.2, 0, 0.5), STEVE, 90, right=60 + q * 0.6)
    s.held(hand, SWORD, 1.5, 45 - q, (0.12, 0.88))
    if blow < 3 and 0 < k:
        swing(s, a, b, k, (240, 130, 40) if blow == 2 else (225, 228, 238), (-0.1, 1.15, 0.9), 1.5)
    for n in range(3):
        s.words(s.on(206 + 24 * n, 34), "123"[n], (240, 130, 40) if n == 2 and blow == 2 else (255, 205, 80) if n == blow else (130, 132, 145))


@scene("armsmaster_special", 36, (0.3, 1.0, 0.5), frames=36, still=lambda s: meadow(s, -3, -2, 4, 3))
def _(s, t):
    k = ease(between(t, 0.3, 0.65))
    out = ease(between(t, 0.42, 0.62))
    for n, (x, z) in enumerate(((2.0, 0.5), (-1.3, -0.6), (0.6, 2.2))):
        d = np.array((x - 0.4, 0, z - 0.5))
        d = d / np.linalg.norm(d) * 0.9 * out
        if t < 0.95:
            face = math.degrees(math.atan2(0.4 - x, 0.5 - z))
            skin = tint(tex(ZOMBIE), (255, 110, 100)) if 0.42 < t < 0.6 else ZOMBIE
            s.person((x + d[0], 0, z + d[2]), skin, face, right=80, left=80)
    hand = s.person((0.4, 0, 0.5), STEVE, 90 - 720 * k, right=85)
    way = hand - np.array((0.4, hand[1], 0.5))
    way = way / np.linalg.norm(way)
    # The blade lies flat while it whirls.
    s.held(hand, SWORD, 1.4, 40 if way @ RIGHT > 0 else -40, (0.12, 0.88), mirrored=way @ RIGHT < 0)
    if 0.3 < t < 0.68:
        s.ring((0.4, 1.1, 0.5), "y", 1.5, t)
    if t < 0.4:
        s.click((-1.9, 2.4, 0.5), 0.2 < t < 0.32)


@scene("armsmaster_roll", 36, (0.2, 1.0, 0.5), frames=36, still=lambda s: meadow(s, -4, -1, 5, 2))
def _(s, t):
    k = between(t, 0.35, 0.7)
    x = -2 + 3.6 * ease(k)
    crouch = 0.1 < t < 0.17 or 0.24 < t < 0.35
    if 0 < k < 1:
        s.person((x, 0.0 - 0.35 * math.sin(k * math.pi), 0.5), STEVE, 90, right=70, left=70, spin=turn("z", -360 * k), sit=True)
    else:
        s.person((x, 0, 0.5), STEVE, 90, crouch=crouch, walk=0)
    # An arrow comes in and finds nobody there.
    fly = path([(0.3, (4.5, 1.3, 0.5)), (0.6, (-3.6, 1.3, 0.5))], t)
    if 0.3 < t < 0.62:
        s.line(fly, fly + (0.7, 0, 0), (190, 160, 110), 0.05, 1.5)
        s.line(fly - (0.08, 0, 0), fly + (0.1, 0, 0), (225, 228, 238), 0.11, 1.6)
    key(s, 60, 30, "Forward", 0.05 < t < 0.7)
    key(s, 145, 30, "Sneak", crouch)
    key(s, 212, 30, "Sneak", 0.24 < t < 0.35)


STONE = {"side": "block/stone"}
ORE = {"side": "block/iron_ore"}


def cave(s):
    s.floor(-3, -1, 5, 2, a="block/stone", b="block/andesite")


@scene("skills_level", 36, (0.6, 1.4, 0.5), frames=40, still=cave)
def _(s, t):
    done = min(int(t * 4), 3)
    part = t * 4 - done
    for n in range(4):
        if n > done or (n == done and part < 0.75):
            s.block((1 + n % 2, 1 - n // 2, 0), ORE if n in (0, 3) else STONE)
    q = 40 * math.sin(part * 6 * math.pi) if part < 0.75 else 0
    hand = s.person((-0.1, 0, 0.5), STEVE, 90, right=60 + q)
    s.held(hand, "item/iron_pickaxe", 0.95, -q * 0.8 + 10, (0.15, 0.85))
    x, y = 1 + done % 2, 1 - done // 2
    if part < 0.8:
        bits(s, (x, y + 0.5, 0.9), (150, 150, 150), t * 6, 6, 0.4, 0.3)
    full = (0.55 + t * 0.75) % 1
    up = t > 0.6
    s.words(s.on(80, 34), "Mining 13" if up else "Mining 12", (110, 210, 90) if up and t < 0.8 else (225, 228, 238))
    bar(s, 146, 16, full, (110, 210, 90))


@scene("skills_ability", 38, (0.8, 1.15, 0.5), frames=40, still=cave)
def _(s, t):
    ready = 0.18 < t < 0.95
    gone = int(between(t, 0.35, 0.9) * 8)
    for n in range(8):
        if n >= gone:
            x, y = 1 + n // 2, 1 - n % 2
            s.block((x, y, 0), STONE)
    walk = 2.2 * between(t, 0.42, 0.9)
    q = 40 * math.sin(t * 40 * math.pi) if 0.33 < t < 0.9 else 0
    hand = s.person((-0.1 + walk, 0, 0.5), STEVE, 90, right=60 + q, walk=20 * math.sin(t * 50) if 0.42 < t < 0.9 else 0)
    s.held(hand, "item/diamond_pickaxe", 0.95, -q * 0.8 + 10, (0.15, 0.85))
    if ready:
        bits(s, hand, (110, 230, 255), t * 4, 9, 0.6, 0.35, 0.07)
    if 0.35 < t < 0.9:
        bits(s, (1 + gone // 2, 1.2, 0.8), (150, 150, 150), t * 8, 9, 0.6, 0.5)
    if t < 0.33:
        s.click((-1.6, 2.2, 0.5), 0.1 < t < 0.2)
    elif t < 0.9:
        s.words((0.2, 2.45, 0.5), "Super Breaker", (110, 190, 255))
