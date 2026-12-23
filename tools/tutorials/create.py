"""The scenes of Create's tutorials. What they show is what this port does (create/README.md)."""

import math

import numpy as np

from .scene import between, ease, path, tex, tint, turn

SCENES = {}
WATER = (63, 118, 228)


def scene(name, zoom, look, frames=24, still=None):
    def add(draw):
        SCENES[name] = {"zoom": zoom, "look": look, "frames": frames, "draw": draw, **({"still": still} if still else {})}
        return draw

    return add


MILLSTONE = {"side": "create:millstone_side", "top": "create:millstone_top", "bottom": "create:millstone_bottom"}
PRESS = {"side": "create:press_side", "top": "create:andesite_casing", "bottom": "create:press_bottom", "north": "create:press_end", "south": "create:press_end"}
DEPOT = {"side": "create:depot_side", "top": "create:depot_top"}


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


GEARBOX = {"side": "create:gearbox_side", "top": "create:gearbox_side", "bottom": "create:gearbox_side", "north": "create:gearbox_top", "south": "create:gearbox_top"}


# First power -----------------------------------------------------------------------------------

def stream_bed(s):
    s.floor(-3, -1, 5, 2)


@scene("create_wheel", 37, (0.55, 0.62, 0.5), still=stream_bed)
def _(s, t):
    water(s, -3, -1, -2, 2, 0, t)
    s.model((-3, 0.55, 0), "water_wheel", "x", 45 * t)
    for x in range(-2, 3):
        s.model((x, 0.55, 0), "shaft", "x", 90 * t)
    s.ring((3.15, 1.05, 0.5), "x", 0.55, t)


@scene("create_cogs", 40, (0.6, 0.85, 0.5), still=lambda s: s.floor(-3, 0, 5, 2, y=-0.6))
def _(s, t):
    # A small one, its neighbour the other way, and a large one that takes two turns of a small one.
    s.model((-2, 0, 0), "cogwheel", "z", 45 * t + 22.5)
    s.model((-1, 0, 0), "cogwheel", "z", -45 * t)
    s.model((1, 0, 0), "cogwheel", "z", 45 * t)
    s.model((2, 1, 0), "large_cogwheel", "z", -22.5 * t + 11.25)
    s.ring((-1.5, 0.5, 1.1), "z", 0.3, t, False)
    s.ring((-0.5, 0.5, 1.1), "z", 0.3, t)


@scene("create_gearbox", 36, (-0.2, 1.0, 0.5), still=lambda s: s.floor(-4, 0, 4, 1))
def _(s, t):
    for x in (-4, -3, -2):
        s.model((x, 0, 0), "shaft", "x", 90 * t)
    s.block((-1, 0, 0), GEARBOX)
    s.model((-1, 1, 0), "shaft", "y", 90 * t)
    for x in (0, 1):
        s.model((x, 0, 0), "shaft", "x", -90 * t)
    s.arrow((-3.8, 1.15, 0.5), (-2.3, 1.15, 0.5))
    s.arrow((-0.5, 2.1, 0.5), (-0.5, 2.7, 0.5))
    s.arrow((0.4, 1.15, 0.5), (1.9, 1.15, 0.5))


@scene("create_stress", 34, (0.4, 0.95, 0.5), frames=40, still=lambda s: s.floor(-4, 0, 5, 1))
def _(s, t):
    # Machines come one by one, until there are too many.
    many = min(int(t * 5) + 1, 4) if t < 0.95 else 4
    stopped = t >= 0.6
    run = min(t, 0.6) / 0.6 * 4
    water(s, -4, 0, -3, 1, 0, run / 4, 0.4)
    s.model((-4, 0, 0), "water_wheel", "x", 45 * run)
    for x in (-3, -2, -1):
        s.model((x, 0, 0), "shaft", "x", 90 * run)
    for n in range(many):
        s.block((n, 0, 0), PRESS | {"south": "create:press_side", "north": "create:press_side", "east": "create:press_end", "west": "create:press_end"})
        if not stopped:
            bits(s, (n + 0.5, 1.05, 0.5), (200, 200, 210), run + n / 3, 4, 0.2, 0.35)
        else:
            for k in range(3):
                u = (t * 5 + k / 3 + n * 0.2) % 1
                g = int(110 + 60 * u)
                s.box((n + 0.4 + 0.1 * k, 1.05 + u * 0.7, 0.4), (n + 0.52 + 0.1 * k, 1.17 + u * 0.7, 0.52), np.full((1, 1, 4), (g, g, g, 255), np.uint8), uv={}, glow=True)
    # How much of the power is in use.
    bar(s, (-0.6, 2.5, 0.5), min(many / 3, 1.0), (230, 70, 60) if many > 3 else (110, 210, 90) if many < 3 else (240, 190, 60))


def bar(s, at, full, rgb, wide=96, high=9):
    p = np.zeros((high, wide, 4), np.uint8)
    p[:] = (18, 19, 27, 255)
    p[1:-1, 1:-1] = (52, 54, 70, 255)
    p[2:-2, 2 : 2 + int((wide - 4) * full)] = (*rgb, 255)
    from .scene import OVER, RIGHT, UP
    k = OVER / s.c.zoom
    s.c.fill(np.asarray(at, dtype=float), RIGHT * wide * k, -UP * high * k, p, 1.0, 1.0, True, 4.0)


# Grinding and pressing -------------------------------------------------------------------------

@scene("create_millstone", 40, (0.0, 0.95, 0.5), frames=32, still=lambda s: s.floor(-3, 0, 3, 1))
def _(s, t):
    for x in (-3, -2, -1):
        s.model((x, 0, 0), "shaft", "x", 180 * t)
    s.block((0, 0, 0), GEARBOX)
    s.block((0, 1, 0), MILLSTONE)
    if t < 0.3:
        s.item(path([(0, (0.5, 3.0, 0.5)), (0.25, (0.5, 2.0, 0.5)), (0.3, (0.5, 1.8, 0.5))], t), "item/wheat", 0.6)
    if 0.25 < t < 0.75:
        bits(s, (0.5, 2.02, 0.5), (222, 190, 110), t * 2, 9)
    if t > 0.7:
        k = between(t, 0.7, 0.85)
        s.item(np.array((0.5 + 1.5 * k, 2.0 + 0.8 * math.sin(math.pi * k) - 1.9 * k, 0.6)), "create:wheat_flour", 0.6)


@scene("create_press", 38, (0.3, 1.45, 0.5), frames=32, still=lambda s: s.floor(-3, 0, 4, 1))
def _(s, t):
    s.block((0, 0, 0), DEPOT)
    down = ease(between(t, 0.25, 0.45)) - ease(between(t, 0.55, 0.75))
    s.item((0.5, 1.0, 0.5), "create:iron_sheet" if 0.48 < t else "item/iron_ingot", 0.62, flat=True, turned=20)
    s.box((0.3, 2.0 - down * 0.85, 0.3), (0.7, 2.0, 0.7), "create:models/axle")
    s.box((0.15, 1.95 - down * 0.85, 0.15), (0.85, 2.12 - down * 0.85, 0.85), "create:press_bottom")
    s.block((0, 2, 0), PRESS | {"south": "create:press_side", "north": "create:press_side", "east": "create:press_end", "west": "create:press_end"})
    for x in (-3, -2, -1):
        s.model((x, 2, 0), "shaft", "x", 180 * t)
    if 0.45 < t < 0.7:
        bits(s, (0.5, 1.08, 0.5), (230, 232, 240), between(t, 0.45, 0.7) / 2, 8, 0.7, 0.3)
    s.frame((0, 1, 0), (1, 2, 1), (110, 190, 255), 0.035)


# Belts -----------------------------------------------------------------------------------------

def belt(s, x0, x1, y, z, t, high=1.0):
    """A belt along x that carries to the east: a block that is `high` tall."""
    top = np.roll(tex("create:belt_top"), int(round(t * 16)), axis=0)
    for x in range(x0, x1):
        end = x in (x0, x1 - 1)
        s.box((x, y, z), (x + 1, y + high, z + 1), {"side": "create:belt_pulley_side" if end else "create:belt_side", "top": np.rot90(top, 1), "bottom": None}, uv={})


@scene("create_belt_place", 38, (0.5, 0.75, 0.5), frames=36, still=lambda s: s.floor(-3, 0, 4, 1))
def _(s, t):
    done = t > 0.62
    if done:
        belt(s, -2, 3, 0, 0, t * 6)
    else:
        for x in (-2, 2):
            s.model((x, 0, 0), "shaft", "z")
        if t > 0.28:
            k = ease(between(t, 0.32, 0.5))
            s.line((-1.5, 0.95, 0.5), (-1.5 + 4 * k, 0.95, 0.5), (110, 230, 120), 0.09)
        s.frame((-2, 0, 0) if t < 0.32 else (2, 0, 0), (-1, 1, 1) if t < 0.32 else (3, 1, 1))
    if t < 0.32:
        s.click((-1.5, 1.6, 0.5), 0.14 < t < 0.24, "create:belt_connector")
    elif t < 0.7:
        s.click((2.0, 1.6, 0.5), 0.5 < t < 0.62, "create:belt_connector")


@scene("create_belt_press", 34, (0.5, 1.45, 0.5), frames=40, still=lambda s: s.floor(-3, 0, 4, 1))
def _(s, t):
    belt(s, -3, 4, 0, 0, t * 5)
    # Three items on their way; the press holds each one below it. One step of the row is one loop.
    at = lambda u: path([(0, (-0.9, 0, 0)), (0.3, (0.5, 0, 0)), (0.7, (0.5, 0, 0)), (1, (1.9, 0, 0))], u)[0]
    down = ease(between(t, 0.35, 0.48)) - ease(between(t, 0.54, 0.68))
    s.item((at(t) - 1.4 - 0.9, 1.0, 0.5), "item/copper_ingot", 0.55, flat=True, turned=15) if t > 0.02 else None
    s.item((at(t), 1.0, 0.5), "create:copper_sheet" if t > 0.5 else "item/copper_ingot", 0.55, flat=True, turned=15)
    s.item((at(t) + 1.4, 1.0, 0.5), "create:copper_sheet", 0.55, flat=True, turned=15)
    s.box((0.3, 2.0 - down * 0.85, 0.3), (0.7, 2.0, 0.7), "create:models/axle")
    s.box((0.15, 1.95 - down * 0.85, 0.15), (0.85, 2.12 - down * 0.85, 0.85), "create:press_bottom")
    s.block((0, 2, 0), PRESS | {"south": "create:press_side", "north": "create:press_side", "east": "create:press_end", "west": "create:press_end"})
    for x in (-3, -2, -1):
        s.model((x, 2, 0), "shaft", "x", 180 * t)
    if 0.46 < t < 0.7:
        bits(s, (0.5, 1.08, 0.5), (240, 160, 110), between(t, 0.46, 0.7) / 2, 8, 0.6, 0.3)


# Mixing and heat -------------------------------------------------------------------------------

BASIN = {"side": "create:basin_side", "top": "create:basin_top"}
MIXER = {"side": "create:mixer_side", "top": "create:mixer_top", "bottom": "create:mixer_bottom"}


def burner(lit):
    return {"side": "create:blaze_burner_" + lit, "top": "create:blaze_burner_" + lit}


def plain(*rgb):
    return np.full((1, 1, 4), (*rgb, 255), np.uint8)


def flames(s, at, t, count=6, rgb=((255, 170, 50), (255, 110, 30)), wide=0.35, high=0.5):
    for n in range(count):
        k = (t * 2 + n / count) % 1
        p = np.asarray(at, dtype=float) + (math.cos(n * 2.4) * wide, high * k, math.sin(n * 2.4) * wide)
        size = 0.1 * (1 - k) + 0.03
        s.box(p - size / 2, p + size / 2, plain(*rgb[n % 2]), uv={}, glow=True)


@scene("create_burner", 42, (0.3, 0.75, 0.5), frames=36, still=lambda s: s.floor(-3, 0, 4, 1))
def _(s, t):
    lit = "empty" if t < 0.3 else "smouldering" if t < 0.65 else "kindled"
    s.block((0, 0, 0), burner(lit))
    if t < 0.3:
        up = 0.08 * math.sin(t * 40)
        blaze = tex("entity/blaze/blaze")
        s.box((-1.75, 0.75 + up, 0.25), (-1.25, 1.25 + up, 0.75), {"side": plain(230, 160, 40), "south": blaze[8:16, 8:16], "top": blaze[0:8, 8:16]}, uv={}, glow=True)
        for n in range(4):
            a = t * 20 + n * math.pi / 2
            x, z = -1.5 + 0.4 * math.cos(a), 0.5 + 0.4 * math.sin(a)
            s.box((x - 0.06, 0.2, z - 0.06), (x + 0.06, 0.65, z + 0.06), plain(250, 200, 70), uv={}, glow=True)
        s.click((-1.2, 1.6, 0.5), 0.15 < t < 0.27, "create:blaze_burner_empty")
    else:
        flames(s, (0.5, 1.0, 0.5), t * 3, 4 if lit == "smouldering" else 9)
    if 0.42 < t < 0.7:
        s.click((0.9, 1.7, 0.5), 0.55 < t < 0.65, "item/coal")


@scene("create_mixer", 31, (0.6, 1.95, 0.5), frames=40, still=lambda s: s.floor(-3, 0, 5, 1))
def _(s, t):
    s.block((0, 0, 0), burner("kindled"))
    flames(s, (0.5, 0.95, 0.9), t * 3, 5, wide=0.4, high=0.25)
    s.block((0, 1, 0), BASIN)
    dip = ease(between(t, 0.25, 0.38)) - ease(between(t, 0.72, 0.85))
    s.box((0.42, 3.0 - 1.0 * dip, 0.42), (0.58, 3.0, 0.58), "create:models/axle")
    for n in range(2):
        a = t * 2 * math.pi * 6 + n * math.pi / 2
        x, z = 0.28 * math.cos(a), 0.28 * math.sin(a)
        low = 2.75 - 0.85 * dip
        for k in (-1, 1):
            s.box((0.45 + k * x, low, 0.45 + k * z), (0.55 + k * x, low + 0.3, 0.55 + k * z), "create:models/hub")
    s.block((0, 3, 0), MIXER)
    s.model((1, 3, 0), "cogwheel", "y", -90 * t * 2)
    s.model((1, 2, 0), "shaft", "y", -90 * t * 2)
    if t < 0.25:
        k = between(t, 0, 0.22)
        s.item((-0.9 + 1.2 * k, 2.5 + 0.7 * math.sin(math.pi * k) - 0.4 * k, 0.7), "item/copper_ingot", 0.55)
        s.item((-1.5 + 2.0 * k, 2.5 + 0.7 * math.sin(math.pi * k) - 0.4 * k, 0.9), "create:zinc_ingot", 0.55)
    elif t < 0.8:
        bits(s, (0.5, 2.0, 0.5), (230, 180, 80), t * 3, 8, 0.4, 0.3)
    if t > 0.84:
        k = ease(between(t, 0.84, 0.95))
        s.item((0.5, 1.9 + 0.2 * k, 1.2), "create:brass_ingot", 0.7)


# Fans ------------------------------------------------------------------------------------------

FAN = {"side": "create:machine_side", "front": "create:fan_front", "back": "create:machine_back"}


def fan(s, middle, rgb, before, after, t):
    for x in (-3, -2):
        s.model((x, 0, 0), "shaft", "x", 180 * t)
    s.block((-1, 0, 0), FAN, "east")
    middle(s)
    for n in range(9):  # The air.
        k = (t * 2 + n / 9) % 1
        x = 0.05 + 3.4 * k
        y, z = 0.5 + 0.3 * math.sin(n * 2.1), 0.5 + 0.35 * math.cos(n * 1.7)
        colour = (215, 225, 240) if k < 0.3 else rgb
        s.box((x, y, z), (x + 0.16, y + 0.035, z + 0.035), plain(*colour), uv={}, glow=True, lift=0.8)
    done = t > 0.62
    s.block((2, 0, 0), DEPOT)
    s.item((2.5, 1.02, 0.5), after if done else before, 0.62, flat=True, turned=15)
    if 0.3 < t < 0.75:
        bits(s, (2.5, 1.05, 0.5), rgb, t * 3, 7, 0.4, 0.35)


@scene("create_fan_wash", 40, (0.35, 0.65, 0.5), frames=32, still=lambda s: s.floor(-3, 0, 4, 1))
def _(s, t):
    fan(s, lambda s: water(s, 0, 0, 1, 1, 0, t), (90, 150, 250), "create:crushed_raw_iron", "item/iron_nugget", t)


@scene("create_fan_smelt", 40, (0.35, 0.65, 0.5), frames=32, still=lambda s: s.floor(-3, 0, 4, 1))
def _(s, t):
    fan(s, lambda s: s.box((0, 0, 0), (1, 0.9, 1), "block/lava_still", uv={}, glow=True), (255, 140, 40), "item/raw_iron", "item/iron_ingot", t)


# Digging and sawing ----------------------------------------------------------------------------

DRILL = {"side": "create:machine_side", "front": "create:drill_front", "back": "create:machine_back"}
SAW = {"side": "create:machine_side", "front": "create:saw_front", "back": "create:machine_back"}


@scene("create_drill", 42, (0.0, 0.7, 0.5), frames=32, still=lambda s: s.floor(-3, 0, 4, 1))
def _(s, t):
    for x in (-3, -2):
        s.model((x, 0, 0), "shaft", "x", 180 * t)
    s.block((-1, 0, 0), DRILL, "east")
    if t < 0.62:
        s.block((0, 0, 0), {"side": "block/cobblestone"})
        n = int(between(t, 0.1, 0.62) * 9.99)
        if t > 0.1:
            s.box((-0.002, 0.002, -0.002), (1.002, 1.002, 1.002), f"block/destroy_stage_{n}", uv={})
        bits(s, (0.05, 0.6, 0.9), (130, 130, 130), t * 3, 6, 0.4, 0.4)
    else:
        k = between(t, 0.62, 0.75)
        s.cube_item((0.5, 0.35 * (1 - k) + 0.05 + 0.04 * math.sin(t * 25), 0.5), "block/cobblestone", 0.32, 180 * t)
    s.block((1, 0, 0), {"side": "block/stone"})
    s.block((2, 0, 0), {"side": "block/stone"})


@scene("create_saw", 24, (0.4, 2.2, 0.5), frames=36, still=lambda s: s.floor(-4, 0, 5, 1, a="block/dirt", b="block/dirt"))
def _(s, t):
    log = {"side": "block/oak_log", "top": "block/oak_log_top", "bottom": "block/oak_log_top"}
    leaf = tint(tex("block/oak_leaves"), (100, 170, 60))
    for x in (-4, -3, -2):
        s.model((x, 0, 0), "shaft", "x", 180 * t)
    s.block((-1, 0, 0), SAW, "east")
    if t < 0.55:
        for y in range(4):
            s.block((0, y, 0), log)
        for x, y in ((-1, 3), (1, 3), (0, 4), (-1, 2), (1, 2)):
            s.block((x, y, 0), {"side": leaf})
        bits(s, (0.1, 0.6, 0.9), (190, 150, 90), t * 4, 7, 0.4, 0.4)
    else:
        k = between(t, 0.55, 0.8)
        for n in range(4):
            y = max(n + 0.5 - 9 * k * k, 0.05)
            s.cube_item((0.2 + n * 0.75 * k + 0.3, y, 0.35 + 0.15 * (n % 2)), log, 0.36, 40 * n)


# Moving structures -----------------------------------------------------------------------------

GLUE = (120, 230, 120)


@scene("create_glue", 42, (0.5, 0.85, 0.5), frames=32, still=lambda s: s.floor(-3, 0, 4, 1))
def _(s, t):
    for x in range(-1, 2):
        s.block((x, 0, 0), {"side": "block/oak_planks"})
    if t < 0.35:
        s.frame((-1, 0, 0), (0, 1, 1), GLUE)
        s.click((-0.6, 1.8, 0.5), 0.15 < t < 0.28, "create:super_glue")
    elif t < 0.65:
        k = ease(between(t, 0.35, 0.5))
        s.frame((-1, 0, 0), (2 * k, 1, 1), GLUE)
        s.click((1.4, 1.8, 0.5), 0.5 < t < 0.62, "create:super_glue")
    else:
        s.frame((-1, 0, 0), (2, 1, 1), GLUE, 0.07)
        bits(s, (0.5, 1.0, 0.5), GLUE, t * 2, 10, 1.4, 0.3)


PISTON = {"side": "create:piston_side", "front": "create:piston_front", "back": "create:piston_back"}


@scene("create_piston", 34, (0.35, 0.85, 0.5), frames=40, still=lambda s: s.floor(-4, 0, 5, 1))
def _(s, t):
    out = 2 * (ease(between(t, 0.05, 0.42)) - ease(between(t, 0.55, 0.92)))
    turn_ = 360 * out / 2
    s.box((-3 + out, 0.38, 0.38), (0 + out, 0.62, 0.62), "create:pole_side", uv={})
    s.block((-1, 0, 0), PISTON, "east")
    s.model((-1, 0, 1), "shaft", "z", turn_)
    s.box((0 + out, 0, 0), (0.25 + out, 1, 1), {"side": "create:piston_side", "east": "create:piston_head", "west": "create:piston_head"})
    for x in (0, 1):
        s.block((x + 0.25 + out, 0, 0), {"side": "block/oak_planks"})
    s.block((0.25 + out, 1, 0), {"side": "block/red_wool"})
    if 0.05 < t < 0.42 or 0.55 < t < 0.92:
        s.ring((-0.5, 0.5, 2.05), "z", 0.35, t, t < 0.5)


@scene("create_bearing", 23, (0.5, 2.15, 0.5), frames=36, still=lambda s: s.floor(-4, -4, 5, 5, a="block/farmland_moist", b="block/farmland_moist"))
def _(s, t):
    # An arm of harvesters goes round over wheat.
    angle = 360 * t
    ripe, young = tint(tex("block/wheat_stage7"), (255, 255, 255)), tex("block/wheat_stage1")
    for x in range(-3, 4):
        for z in range(-3, 4):
            r = math.hypot(x, z)
            if r < 0.5 or r > 3.4:
                continue
            behind = (angle + math.degrees(math.atan2(z, x))) % 360  # How long ago the arm came by.
            p = young if behind < 150 else ripe
            s.c.quad((x, 1.0, z + 0.5), (1, 0, 0), (0, -1, 0), p, 1.0, both=True)
            s.c.quad((x + 0.5, 1.0, z), (0, 0, 1), (0, -1, 0), p, 0.85, both=True)
    spin = turn("y", angle)
    pivot = (0.5, 1.5, 0.5)
    for n in range(0, 4):
        s.box((n, 1.05, 0), (n + 1, 2.05, 1), {"side": "create:harvester_side" if n else "block/oak_planks", "north": "create:harvester_front" if n else "block/oak_planks"}, uv={}, spin=spin, pivot=pivot)
    s.block((0, 2.05, 0), {"side": "create:bearing_side", "front": "create:bearing_front", "back": "create:machine_back"}, "down")
    s.model((0, 3.05, 0), "shaft", "y", angle)


@scene("create_windmill", 21, (0.4, 2.45, 0.5), frames=32, still=lambda s: s.floor(-4, -2, 5, 3))
def _(s, t):
    # The sails look alike after a quarter turn.
    for y in range(3):
        s.block((0, y, -1), {"side": "block/stone_bricks"})
    s.block((0, 3, -1), {"side": "create:bearing_side", "front": "create:windmill_front", "back": "create:machine_back"}, "south")
    s.model((0, 3, -2), "shaft", "z", 90 * t)
    spin, pivot = turn("z", -90 * t), (0.5, 3.5, 0.5)
    s.box((0, 3, 0), (1, 4, 1), "block/oak_planks", uv={}, spin=spin, pivot=pivot)
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        for k in (1, 2):
            s.box((dx * k + 0.02, 3 + dy * k + 0.02, 0.35), (dx * k + 0.98, 3.98 + dy * k, 0.65), "create:white_sail", uv={}, spin=spin, pivot=pivot)
    s.ring((0.5, 3.5, 1.2), "z", 0.55, t, False)


# Fluids and steam ------------------------------------------------------------------------------

PIPE = "create:fluid_pipe_side"
TANK = {"side": "create:fluid_tank_side", "top": "create:fluid_tank_top", "bottom": "create:fluid_tank_top"}


def pipe(s, x, y, z):
    s.block((x, y, z), {"side": PIPE, "top": PIPE, "east": "create:fluid_pipe_end", "west": "create:fluid_pipe_end"})


@scene("create_pump", 34, (0.35, 0.95, 0.5), frames=32, still=lambda s: s.floor(-4, 0, 5, 1, y=0))
def _(s, t):
    water(s, -4, 0, -3, 1, 0, t, 0.85)
    for x in (-3, -2, 0, 1):
        pipe(s, x, 0, 0)
    s.block((-1, 0, 0), {"side": "create:pump_side", "front": "create:pump_front", "back": "create:fluid_pipe_end"}, "east")
    s.model((-1, 1, 0), "cogwheel", "x", 180 * t)
    for y in (0, 1):
        s.block((2, y, 0), TANK)
    # How full the tank is, beside it.
    s.box((3.05, 0.05, 0.3), (3.3, 0.05 + 1.85 * t, 0.7), plain(70, 130, 240), uv={}, glow=True)
    s.frame((3.05, 0.05, 0.3), (3.3, 1.9, 0.7), (225, 228, 238), 0.03)
    for n in range(6):
        k = (t * 3 + n / 6) % 1
        x = -3 + 5 * k
        s.box((x, 1.03, 0.44), (x + 0.14, 1.07, 0.56), plain(110, 170, 255), uv={}, glow=True, lift=0.3)


@scene("create_steam", 25, (0.7, 2.1, 0.5), frames=32, still=lambda s: s.floor(-3, -1, 5, 2))
def _(s, t):
    for x in (0, 1):
        for z in (-1, 0):
            s.block((x, 0, z), burner("kindled"))
            for y in (1, 2):
                s.block((x, y, z), TANK)
    flames(s, (1.0, 0.95, 1.05), t * 3, 8, wide=0.8, high=0.2)
    s.block((2, 2, 0), {"side": "create:steam_engine_side", "front": "create:steam_engine_front"}, "east")
    push = 0.35 + 0.25 * math.sin(4 * math.pi * t)
    s.box((3.0, 2.42, 0.42), (3.0 + push + 0.3, 2.58, 0.58), "create:models/axle")
    for z in (-1, 0, 1):
        s.model((4, 2, z), "shaft", "z", 360 * t)
    for n in range(5):
        k = (t * 2 + n / 5) % 1
        g = int(225 - 50 * k)
        size = 0.12 + 0.2 * k
        p = np.array((2.5 + 0.15 * math.sin(n * 2), 3.05 + 1.1 * k, 0.5))
        s.box(p - size / 2, p + size / 2, plain(g, g, g), uv={}, glow=True, alpha=1.0)
    pipe(s, -1, 1, 0)
    pipe(s, -2, 1, 0)


# Moving things by themselves -------------------------------------------------------------------

FUNNEL = {"side": "create:andesite_funnel_side", "front": "create:andesite_funnel_front", "back": "create:andesite_funnel_side"}
CHEST = {"side": "block/barrel_side", "top": "block/barrel_top", "bottom": "block/barrel_bottom"}


@scene("create_funnel", 36, (0.5, 0.95, 0.5), frames=40, still=lambda s: s.floor(-3, 0, 4, 1))
def _(s, t):
    # Out of one barrel, along the belt, into the other.
    s.block((-3, 1, 0), CHEST)
    s.block((3, 1, 0), CHEST)
    s.block((-3, 0, 0), {"side": "create:andesite_casing"})
    s.block((3, 0, 0), {"side": "create:andesite_casing"})
    belt(s, -2, 3, 0, 0, t * 4)
    for n in range(3):
        x = -1.5 + 4 * ((t + n / 3) % 1)
        s.item((x, 1.0, 0.5), "item/apple", 0.5, flat=True)
    s.box((-2, 1, 0.1), (-1.5, 1.9, 0.9), {"side": "create:andesite_funnel_side", "east": "create:andesite_funnel_front"}, uv={})
    s.box((2.5, 1, 0.1), (3, 1.9, 0.9), {"side": "create:andesite_funnel_side", "west": "create:andesite_funnel_front"}, uv={})
    s.arrow((-1.6, 2.35, 0.5), (-0.6, 2.35, 0.5))
    s.arrow((1.6, 2.35, 0.5), (2.6, 2.35, 0.5))


@scene("create_arm", 34, (0.5, 0.95, 0.5), frames=40, still=lambda s: s.floor(-3, -1, 4, 2))
def _(s, t):
    s.block((-2, 0, 0), DEPOT)
    s.block((2, 0, 0), {"side": "create:millstone_side", "top": "create:millstone_top"})
    s.block((0, 0, 0), {"side": "create:arm_side", "top": "create:arm_top"})
    s.model((0, 0, -1), "cogwheel", "y", 180 * t)
    # The arm swings from the depot to the millstone and back.
    k = ease(between(t, 0.2, 0.45)) - ease(between(t, 0.65, 0.9))
    a = math.pi * (1 - k)
    dip = 1 - max(0, 1 - 9 * abs(t - 0.12)) * 0.45 - max(0, 1 - 9 * abs(t - 0.55)) * 0.45
    foot = np.array((0.5, 1.0, 0.5))
    elbow = foot + (0.75 * math.cos(a), 1.15, 0.75 * math.sin(a))
    hand = foot + (2.0 * math.cos(a), 0.15 + 0.55 * dip, 2.0 * math.sin(a))
    for p, q in ((foot, elbow), (elbow, hand)):
        for n in range(9):
            m = p + (q - p) * n / 8
            s.box(m - 0.09, m + 0.09, plain(214, 160, 70), uv={})
    s.box(elbow - 0.14, elbow + 0.14, plain(120, 90, 50), uv={})
    s.box(hand - 0.12, hand + 0.12, plain(120, 90, 50), uv={})
    if 0.14 < t < 0.57:
        s.item(hand - (0, 0.55, 0), "item/wheat", 0.5)
    if t < 0.14 or t > 0.8:
        s.item((-1.5, 1.02, 0.5), "item/wheat", 0.55, flat=True)
    if t > 0.57:
        bits(s, (2.5, 1.05, 0.5), (222, 190, 110), t * 3, 6)
    s.frame((-2, 0, 0), (-1, 1, 1), (110, 190, 255), 0.035)
    s.frame((2, 0, 0), (3, 1, 1), (240, 130, 40), 0.035)


@scene("create_crafter", 31, (0.6, 1.45, 0.5), frames=40, still=lambda s: s.floor(-3, -1, 5, 2))
def _(s, t):
    order = [(x, y) for y in (2, 1, 0) for x in range(3)]
    for x in range(3):
        for y in range(3):
            s.block((x - 1, y, 0), {"side": "create:crafter_side", "south": "create:crafter_front"})
    s.model((-2, 0, 0), "cogwheel", "z", 180 * t)
    s.model((-2, 0, -1), "shaft", "z", 180 * t)
    come = ease(between(t, 0.5, 0.68))
    for n, p in enumerate(order):
        if t > 0.03 + 0.045 * n and t < 0.68:
            x, y = p[0] + (2 - p[0]) * come, p[1] + (0 - p[1]) * come
            s.item((x - 0.5, y + 0.2, 1.05), "item/apple" if p == (1, 1) else "item/gold_ingot", 0.6, lift=0.4)
    if t > 0.68:
        k = ease(between(t, 0.68, 0.8))
        s.item((1.5 + 1.0 * k, 0.2 - 0.15 * k, 1.05 + 0.4 * k), "item/golden_apple", 0.8, lift=0.4)
        if t < 0.85:
            bits(s, (1.5, 0.6, 1.1), (255, 230, 140), t * 3, 7)
    if t < 0.45:
        s.click((0.9, 3.4, 0.5), int(t * 28) % 2 == 0)


@scene("create_deployer", 36, (0.4, 1.4, 0.5), frames=32, still=lambda s: s.floor(-3, 0, 4, 1))
def _(s, t):
    down = ease(between(t, 0.2, 0.4)) - ease(between(t, 0.5, 0.75))
    s.block((0, 0, 0), {"side": "create:andesite_casing"} if t > 0.45 else {"side": "block/stripped_oak_log", "top": "block/stripped_oak_log_top"})
    s.box((0.38, 2.0 - 0.75 * down, 0.38), (0.62, 2.0, 0.62), "create:models/axle")
    s.box((0.3, 1.8 - 0.75 * down, 0.3), (0.7, 2.0 - 0.75 * down, 0.7), "create:models/hub")
    if t < 0.45 or t > 0.78:
        s.item((0.5, 1.45 - 0.75 * down + 0.05, 0.75), "create:andesite_alloy", 0.42, lift=0.5)
    s.block((0, 2, 0), {"side": "create:deployer_side", "front": "create:deployer_front", "back": "create:deployer_back"}, "down")
    for x in (-3, -2, -1):
        s.model((x, 2, 0), "shaft", "x", 180 * t)
    if 0.42 < t < 0.7:
        bits(s, (0.5, 1.05, 0.5), (200, 205, 200), between(t, 0.42, 0.7) / 2, 8, 0.6, 0.3)


# Trains ----------------------------------------------------------------------------------------

def track(s, x0, x1, z=0):
    for x in range(x0, x1):
        s.box((x, 0, z), (x + 1, 0.3, z + 1), {"side": "create:track_side", "top": np.rot90(tex("create:track_top"))}, uv={f: (0, 0, 16, 16) if f in ("up", "down") else (0, 11, 16, 16) for f in ("up", "down", "north", "south", "east", "west")})


STATION = {"side": "create:station_side", "top": "create:station_top"}
BOGEY = {"side": "create:bogey_side", "top": "create:railway_casing", "bottom": "create:railway_casing"}


def train(s, x, parts=5, t=0.0):
    if parts > 0:
        s.block((x, 0.3, 0), BOGEY)
    if parts > 1:
        s.block((x + 2, 0.3, 0), BOGEY)
    if parts > 2:
        for n in range(3):
            s.block((x + n, 1.3, 0), {"side": "create:railway_casing"})
    if parts > 3:
        s.block((x + 2, 2.3, 0), {"side": "create:controls_side", "front": "create:controls_front", "top": "create:controls_top", "back": "create:controls_side"}, "west")
    if parts > 4:
        s.block((x, 2.3, 0), CHEST)


@scene("create_train_build", 27, (0.4, 1.4, 0.5), frames=40, still=lambda s: (s.floor(-4, 0, 5, 2), track(s, -4, 5)))
def _(s, t):
    s.block((-2, 0, 1), STATION)
    train(s, -1, min(int(t * 7) + 1, 5))
    if t > 0.74:
        s.frame((-1, 0.3, 0), (2, 3.3, 1), GLUE)
        s.click((-1.8, 1.6, 1.0), 0.84 < t < 0.95)


@scene("create_train_run", 25, (0.4, 1.3, 0.5), frames=40, still=lambda s: (s.floor(-6, 0, 7, 2), track(s, -6, 7)))
def _(s, t):
    s.block((-5, 0, 1), STATION)
    s.block((5, 0, 1), STATION)
    go = 6 * (ease(between(t, 0.08, 0.45)) - ease(between(t, 0.58, 0.95)))
    train(s, -5 + go)
    if t < 0.08 or t > 0.95:
        s.frame((-5, 0, 1), (-4, 1, 2))
    elif 0.45 < t < 0.58:
        s.frame((5, 0, 1), (6, 1, 2))
