"""The scenes of the plugins that need only one or two."""

import math

import numpy as np

from .common import ALEX, STEVE, bits, book, flames, meadow, plain
from .scene import OVER, RIGHT, UP, between, ease, letters, path, tex, tint, turn

SCENES = {}
scene = book(SCENES)
GOLD = (255, 205, 80)
GREY = (225, 228, 238)
PURPLE = (190, 110, 240)


def icon(s, picture, x, y, wide):
    """A flat picture at a place of the finished animation, over those that were put there before."""
    p = tex(picture) if isinstance(picture, str) else picture
    k = OVER / s.c.zoom
    s.layer = getattr(s, "layer", 6.0) + 0.01
    s.c.fill(s.on(x, y), RIGHT * wide * k, -UP * wide * p.shape[0] / p.shape[1] * k, p, 1.0, 1.0, True, s.layer)


# Essentials ------------------------------------------------------------------------------------

def bed(s, x, z):
    s.box((x, 0, z), (x + 1, 0.5, z + 2), {"side": plain(160, 40, 40), "top": plain(190, 45, 45), "bottom": None}, uv={})
    s.box((x, 0.5, z), (x + 1, 0.56, z + 0.6), plain(235, 235, 235), uv={})


def home(s):
    meadow(s, -5, -1, -1, 2)
    s.floor(1, -1, 5, 2, a="block/stone", b="block/andesite")
    bed(s, -4, -1)
    for y in (0, 1):
        s.block((4, y, 0), {"side": "block/diamond_ore" if y else "block/stone"})


@scene("essentials_home", 29, (0.1, 1.3, 0.5), frames=44, still=home)
def _(s, t):
    if t < 0.28 or t > 0.72:
        s.person((-2.2, 0, 0.5), STEVE, 30)
        if t < 0.28:
            s.words((-2.2, 2.2, 0.5), "/sethome", GOLD if t < 0.22 else GREY)
        elif t < 0.88:
            bits(s, (-2.2, 0.9, 0.5), PURPLE, t * 3, 12, 0.8, 0.7, 0.08)
    else:
        q = 35 * math.sin(t * 30 * math.pi) if t < 0.52 else 0
        hand = s.person((2.7, 0, 0.5), STEVE, 90, right=55 + q)
        s.held(hand, "item/iron_pickaxe", 0.95, 10 - q * 0.8, (0.15, 0.85))
        if t > 0.54:
            s.words((2.7, 2.2, 0.5), "/home", GOLD)


@scene("essentials_tpa", 29, (0.1, 1.3, 0.5), frames=40, still=home)
def _(s, t):
    s.person((-2.2, 0, 0.5), ALEX, 60)
    if t < 0.62:
        s.person((2.7, 0, 0.5), STEVE, 300)
    else:
        s.person((-3.4, 0, 1.2), STEVE, 60)
        if t < 0.8:
            bits(s, (-3.4, 0.9, 1.2), PURPLE, t * 3, 12, 0.8, 0.7, 0.08)
    if 0.05 < t < 0.6:
        s.words((2.7, 2.2, 0.5), "/tpa Alex", GOLD if t < 0.3 else GREY)
    if 0.32 < t < 0.75:
        s.words((-2.2, 2.2, 0.5), "/tpaccept", GOLD)


# Maps ------------------------------------------------------------------------------------------

def land():
    """A made-up piece of map, seamless from side to side."""
    n = 96
    y, x = np.mgrid[0:n, 0:n] * 2 * math.pi / n
    h = np.sin(x + 0.6) * np.cos(2 * y) + 0.6 * np.sin(2 * x + y) + 0.4 * np.cos(3 * y - x) + 0.25 * np.sin(5 * x + 3 * y)
    out = np.zeros((n, n, 4), np.uint8)
    for low, rgb in ((-9, (63, 100, 200)), (-0.55, (80, 125, 220)), (-0.35, (225, 210, 160)), (-0.15, (120, 180, 85)), (0.5, (70, 130, 60)), (1.1, (150, 150, 150)), (1.5, (235, 240, 245))):
        out[h > low] = (*rgb, 255)
    return out


@scene("maps_minimap", 34, (0.6, 1.15, 0.5), frames=36)
def _(s, t):
    # The ground goes by, two blocks each time round.
    g = tint(tex("block/grass_block_top"), (110, 175, 75))
    far = np.roll(np.tile(g, (3, 9, 1)), -int(round(t * 32)), axis=1)
    s.box((-4, -0.3, -1), (5, 0, 2), {"up": far, "south": np.tile(tex("block/dirt")[:5], (1, 9, 1)), "east": np.tile(tex("block/dirt")[:5], (1, 3, 1)), "down": None, "north": None, "west": None}, uv={}, light=0.85)
    hand = s.person((-0.6, 0, 0.5), STEVE, 90, walk=30 * math.sin(t * 8 * math.pi), right=45)
    s.held(hand, "item/filled_map", 0.6, 0, (0.5, 0.6))
    shift = int(round(t * 96))
    m = np.roll(LAND, -shift, axis=1)[18:66, 18:66]
    icon(s, np.full((1, 1, 4), (18, 19, 27, 255), np.uint8), 178, 14, 102)
    icon(s, m, 181, 17, 96)
    icon(s, dot((255, 255, 255)), 224, 60, 10)
    flag = (170 - t * 192) % 192
    if flag < 88:
        icon(s, dot((230, 70, 60)), 181 + flag, 36, 8)


def dot(rgb):
    p = np.full((5, 5, 4), (25, 26, 36, 255), np.uint8)
    p[1:4, 1:4] = (*rgb, 255)
    return p


LAND = land()


# Compendium ------------------------------------------------------------------------------------

def slot(s, x, y, picture=None, wide=26, lit=False):
    p = np.full((13, 13, 4), (52, 54, 70, 255), np.uint8)
    p[0], p[:, 0] = (18, 19, 27, 255), (18, 19, 27, 255)
    if lit:
        p[[0, -1]], p[:, [0, -1]] = (*GOLD, 255), (*GOLD, 255)
    icon(s, p, x, y, wide)
    if picture:
        icon(s, picture, x + 3, y + 3, wide - 6)


@scene("compendium_look", 40, (0.0, 0.0, 0.0), frames=36)
def _(s, t):
    icon(s, "compendium:compendium", 14, 40, 64)
    found = ["item/iron_ingot", "item/iron_pickaxe", "item/iron_sword", "item/iron_helmet", "item/iron_boots", "item/iron_door"]
    typed = "iron"[: int(between(t, 0.05, 0.3) * 4.01)]
    field = np.full((13, 60, 4), (18, 19, 27, 255), np.uint8)
    icon(s, field, 92, 18, 120)
    if typed:
        for n, c in enumerate(typed):
            g = letters()[ord(c)]
            p = np.zeros((*g.shape, 4), np.uint8)
            p[g] = (*GREY, 255)
            icon(s, p, 100 + sum(letters()[ord(x)].shape[1] * 2 + 2 for x in typed[:n]), 24, g.shape[1] * 2)
    if 0.3 < t < 0.62:
        for n, p in enumerate(found):
            slot(s, 92 + 30 * n, 58, p, lit=n == 1 and t > 0.5)
        if t > 0.42:
            s.click(s.on(130, 98), 0.54 < t)
    elif t >= 0.62:
        grid = {(0, 0): 1, (1, 0): 1, (2, 0): 1, (1, 1): 2, (1, 2): 2}
        for (x, y) in [(x, y) for y in range(3) for x in range(3)]:
            slot(s, 92 + 28 * x, 52 + 28 * y, (None, "item/iron_ingot", "item/stick")[grid.get((x, y), 0)])
        arrow = np.zeros((9, 14, 4), np.uint8)
        arrow[3:6, :9] = (*GREY, 255)
        for n in range(5):
            arrow[n : 9 - n, 9 + n] = (*GREY, 255)
        icon(s, arrow, 186, 84, 28)
        slot(s, 226, 74, "item/iron_pickaxe", 40, True)


# Landmarks -------------------------------------------------------------------------------------

def tower(s, x, z, far=1.0):
    wall = {"side": "block/stone_bricks"}
    for y in range(4):
        for i in range(2):
            for k in range(2):
                s.block((x + i, y, z + k), {"side": "block/mossy_stone_bricks"} if (i + y + k) % 3 == 0 else wall)
    for i, k in ((0, 0), (1, 1), (0, 1), (1, 0)):
        if (i + k) % 2:
            s.block((x + i, 4, z + k), wall)


@scene("landmarks_pathfinder", 26, (0.4, 1.7, 0.5), frames=40, still=lambda s: (meadow(s, -6, -2, 7, 3), tower(s, 4, -1)))
def _(s, t):
    x = path([(0.4, (-4.5, 0, 0)), (0.9, (2.6, 0, 0))], t)[0]
    going = 0.4 < t < 0.9
    hand = s.person((x, 0, 0.5), STEVE, 90, walk=30 * math.sin(t * 24 * math.pi) if going else 0, right=60)
    s.held(hand, "landmarks:pathfinder", 0.75, 0, (0.5, 0.7))
    if t > 0.2:
        for n in range(6):
            k = (n + t * 6 % 1) / 6
            p = hand + (0.6 + (4.2 - hand[0] - 0.6) * k, 0.2 + 0.4 * k, 0)
            if p[0] < 4.2 and p[0] > hand[0] + 0.4:
                s.box(p - 0.08, p + 0.08, plain(*GOLD), uv={}, glow=True, lift=1.0)
    if t < 0.3:
        s.click((-4.9, 2.3, 0.5), 0.1 < t < 0.22, "landmarks:pathfinder")
    if t > 0.88:
        s.frame((4, 0, -1), (6, 5, 1), GOLD, 0.07)


# Emberdeep and Lastlight -----------------------------------------------------------------------

def gate(s, x, lit, t):
    for y in range(5):
        for i in range(4):
            if y in (0, 4) or i in (0, 3):
                s.block((x + i, y, 0), {"side": "block/obsidian"})
    if lit:
        p = np.roll(tex("block/nether_portal"), 4 * int(t * 4), axis=0).copy()
        p[..., 3] = 255
        s.box((x + 1, 1, 0.4), (x + 3, 4, 0.6), {"south": np.tile(p, (3, 2, 1)), "side": None, "top": None, "bottom": None, "north": None, "east": None, "west": None}, uv={}, alpha=0.8, glow=True)


def nether(s):
    s.floor(-6, -2, 0, 3, a="block/netherrack", b="block/netherrack")
    s.floor(0, -2, 6, 3, a="block/blackstone", b="block/basalt_top")
    for x, z, h in ((4, -1, 3), (2, -2, 2), (5, 1, 1)):
        for y in range(h):
            s.block((x, y, z), {"side": "block/quartz_block_side", "top": "block/quartz_block_top"})


@scene("emberdeep_go", 22, (0.0, 1.9, 0.5), frames=40, still=nether)
def _(s, t):
    gate(s, -6, True, t)
    x = -4 + 7.2 * between(t, 0.15, 0.85)
    going = 0.15 < t < 0.85
    if t < 0.95:
        s.person((x, 0, 1.4), STEVE, 90, walk=30 * math.sin(t * 28 * math.pi) if going else 0)
    flames(s, (1.5, 0, -0.5), t, 6)
    if x > 0:
        s.words((2.6, 4.2, 0.5), "Quartz Steppe", GOLD)


def isle(s):
    for x, z, h in ((-5, -1, 3), (-4, -1, 3), (-3, -1, 2), (-2, -1, 1)):
        for k in range(3):
            for y in range(h if k < 2 else 1):
                s.block((x, -1 - y, z + k), {"side": "block/end_stone"})


@scene("lastlight_feather", 24, (-0.4, 0.1, 0.5), frames=44, still=isle)
def _(s, t):
    at = path([(0, (-4.2, 0, 0.5)), (0.25, (-0.9, 0, 0.5)), (0.5, (0.2, -4.2, 0.5))], t)
    if t < 0.5:
        s.person(at, STEVE, 90, walk=30 * math.sin(t * 40 * math.pi) if t < 0.25 else 0, right=0 if t < 0.25 else 150, left=0 if t < 0.25 else 150)
    if 0.42 < t < 0.7:
        up = path([(0.42, (0.2, -2.8, 0.5)), (0.7, (-3.5, 1.4, 0.5))], t)
        s.item(up, "lastlight:void_feather", 1.3, lift=3)
        bits(s, up + (0, 0.5, 0), PURPLE, t * 4, 12, 0.9, 0.5, 0.1)
    if t > 0.66:
        s.person((-3.6, 0, 0.5), STEVE, 60)
        if t < 0.85:
            bits(s, (-3.6, 0.9, 0.5), PURPLE, t * 3, 12, 0.9, 0.7, 0.1)


# Unique Mobs and Saga --------------------------------------------------------------------------

def armed(name):
    return f"uniquemobs:bosses/{name}_chestplate"


@scene("uniquemobs_boss", 31, (0.2, 1.65, 0.5), frames=40, still=lambda s: meadow(s, -4, -2, 5, 3))
def _(s, t):
    step = 18 * math.sin(t * 4 * math.pi)
    s.person((-2.4, 0, -0.4), "entity/zombie/zombie", 40, walk=step, right=80, left=80, over="uniquemobs:faces/pirate")
    s.person((-0.9, 0, 1.1), "entity/zombie/zombie", 30, walk=-step, right=80, left=80, over="uniquemobs:faces/clown")
    s.person((1.7, 0, 0.3), "entity/zombie/zombie", 20, walk=step * 0.7, right=80, left=80, size=1.35, over=armed("butcher"))
    s.words((1.7, 2.75, 0.3), "Butcher", (230, 70, 60))
    stars = min(int(t * 5) + 1, 3)
    for n in range(3):
        if n < stars:
            s.sprite(s.on(163 + 16 * n, 6), "...y...\n...y...\nyyyyyyy\n.yyyyy.\n..yyy..\n.yy.yy.\n.y...y.", {"y": GOLD}, 2)


@scene("saga_lantern", 29, (0.6, 1.1, 0.5), frames=40, still=lambda s: meadow(s, -6, -2, 7, 3))
def _(s, t):
    # The Hearth: a fire, a hut and Maren.
    for x in range(2):
        for y in range(2):
            s.block((4 + x, y, -2), {"side": "block/oak_planks"})
    s.box((3.7, 2, -2.2), (6.3, 2.4, -0.8), "block/spruce_planks", uv={})
    s.box((3.6, 0, -0.1), (4.4, 0.2, 0.7), "block/oak_log", uv={})
    flames(s, (4.0, 0.2, 0.3), t * 2, 9, high=0.9)
    s.person((3.0, 0, -1.3), "saga:skins/maren", 330)
    x = -4.0 + 5.6 * ease(between(t, 0.15, 0.85))
    going = 0.15 < t < 0.85
    hand = s.person((x, 0, 0.5), STEVE, 90, walk=28 * math.sin(t * 24 * math.pi) if going else 0, right=60)
    s.held(hand, "saga:item/lantern", 0.75, 0, (0.5, 0.2))
    for n in range(7):
        k = (n + t * 8 % 1) / 7
        p = hand + (0.5 + 4.6 * k, 0.1 + 0.15 * math.sin(k * 9), 0)
        if p[0] < 3.3:
            s.box(p - 0.08, p + 0.08, plain(255, 230, 140), uv={}, glow=True, lift=1.0)


# Haversack -------------------------------------------------------------------------------------

def packed(s, x, z, skin, facing, tier="iron", colour="plain", **more):
    """Somebody with a backpack on."""
    hand = s.person((x, 0, z), skin, facing, **more)
    spin = turn("y", 180 + facing)
    mine = {k: f"haversack:{k}_{tier}" for k in ("strap", "metal", "roll")} | {"cloth": f"haversack:cloth_{colour}", "glow": "haversack:glow"}
    for part in ("cloth", f"frame_{tier}", "straps"):
        s.mesh((x - 0.5, 0.64, z - 0.5), "haversack", part, mine, spin, (0.5, 0.0, 0.5))
    return hand


def camp(s):
    meadow(s, -5, -1, 5, 2)
    s.block((3, 0, 0), {"side": "block/oak_log", "top": "block/oak_log_top", "bottom": "block/oak_log_top"})


@scene("haversack_wear", 52, (0.0, 1.05, 0.5), frames=44, still=camp)
def _(s, t):
    turned = 30 + 130 * ease(between(t, 0.3, 0.5))
    if t < 0.24:
        hand = s.person((-0.9, 0, 0.5), STEVE, turned, right=55 + (18 if 0.16 < t < 0.2 else 0))
        s.held(hand, "haversack:iron_backpack", 0.8, 0, (0.5, 0.25))
        return
    low = 0.56 < t < 0.61 or 0.66 < t < 0.71
    packed(s, -0.9, 0.5, STEVE, turned, crouch=low)
    if 0.55 < t < 0.74:
        s.words((-0.9, 2.15, 0.5), "sneak, sneak", GOLD if low else GREY)
    if t > 0.72:
        for n in range(18):
            slot(s, 168 + 18 * (n % 6), 34 + 18 * (n // 6), {0: "item/diamond", 1: "item/bread", 2: "item/iron_pickaxe", 6: "item/apple", 7: "item/coal"}.get(n), 18)


@scene("haversack_kit", 52, (0.0, 1.05, 0.5), frames=44, still=camp)
def _(s, t):
    colour = "plain" if t < 0.45 else "cyan"
    packed(s, -1.3, 0.5, ALEX, 160, "netherite" if t > 0.82 else "diamond", colour)
    for n, name in enumerate(("magnet", "collector", "lunch_box")):
        slot(s, 150 + 32 * n, 40, f"haversack:{name}" if t > 0.08 + 0.1 * n else None, 30)
    slot(s, 252, 40, "item/cyan_dye" if t > 0.45 else None, 30, lit=0.4 < t < 0.55)
    # What lies around comes along.
    k = ease(between(t, 0.55, 0.8))
    if 0.5 < t < 0.8:
        for n, name in enumerate(("item/raw_iron", "item/coal")):
            s.item((2.4 + 0.7 * n - 3.4 * k, 0.05 + 0.6 * k, 0.9), name, 0.5)
