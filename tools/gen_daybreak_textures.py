"""Draws the block pictures of the Daybreak plugin, from nothing: no picture of the game goes in.

    python3 tools/gen_daybreak_textures.py [preview.png]

Each block is drawn as heights and colours, 32 pixels wide and repeating without a seam, and from
those come, into daybreak/assets/:

    <name>.png     the picture, for both editions
    <name>_n.png   Java: slopes and corner shade (labPBR 1.3)
    <name>_s.png   Java: smoothness, reflectance, light coming through, glow (labPBR 1.3)
    <name>_h.png   Bedrock: heights
    <name>_m.png   Bedrock: metalness, emissive, roughness, subsurface
"""
import sys
import zlib
from pathlib import Path

import numpy as np
from PIL import Image

N = 32
OUT = Path(__file__).resolve().parent.parent / "daybreak" / "assets"
Y, X = np.mgrid[0:N, 0:N].astype(float)


def rng(name):
    return np.random.default_rng(zlib.crc32(name.encode()))


def noise(r, cells, cy=None):
    """Smooth noise from 0 to 1 that repeats; `cells` waves across (and `cy` down)."""
    cy = cy or cells
    g = r.random((cy, cells))
    x, y = X * cells / N, Y * cy / N
    x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = x - x0, y - y0
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    a, b = g[y0 % cy, x0 % cells], g[y0 % cy, (x0 + 1) % cells]
    c, d = g[(y0 + 1) % cy, x0 % cells], g[(y0 + 1) % cy, (x0 + 1) % cells]
    return (a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy


def layers(r, cells, n=3, keep=0.5):
    total, weight, w = 0, 0, 1.0
    for i in range(n):
        total = total + noise(r, min(cells * 2 ** i, N)) * w
        weight, w = weight + w, w * keep
    v = total / weight
    return (v - v.min()) / (v.max() - v.min())


def blur(a, times=1):
    for _ in range(times):
        a = (a * 2 + np.roll(a, 1, 0) + np.roll(a, -1, 0) + np.roll(a, 1, 1) + np.roll(a, -1, 1)) / 6
    return a


def stones(r, count, squash=1.0, even=0.6):
    """Cells around points: the distance to the edge between two, and which cell each pixel is in."""
    pts = []
    for _ in range(count):  # each point as far from the others as it gets
        best = max((r.random(2) * N for _ in range(int(1 + 12 * even))),
                   key=lambda p: min([np.hypot(*(np.abs((p - q + N / 2) % N - N / 2))) for q in pts] or [0]))
        pts.append(best)
    d = np.stack([np.hypot((X - p[0] + N / 2) % N - N / 2, ((Y - p[1] + N / 2) % N - N / 2) * squash) for p in pts])
    order = np.sort(d, 0)
    return order[1] - order[0], d.argmin(0)


def steps(v, n):
    """Few tones, as pixel art has them."""
    return np.clip(np.round(v * (n - 1)) / (n - 1), 0, 1)


def ramp(v, *colours):
    c = np.array(colours, float)
    at = np.clip(v, 0, 1) * (len(c) - 1)
    i = np.minimum(at.astype(int), len(c) - 2)
    f = (at - i)[..., None]
    return c[i] * (1 - f) + c[i + 1] * f


def edge_light(h, strength):
    """What light from the upper left does to the heights, drawn in lightly as the game's pictures have it."""
    return np.clip((h - np.roll(np.roll(h, 1, 0), 1, 1)) * strength, -1, 1)


def shade(rgb, amount):
    return rgb * (1 + amount[..., None])


BLOCKS = {}


def block(java, bedrock=None):
    def add(f):
        BLOCKS[java] = (f, bedrock or java)
        return f
    return add


class Made:
    """A drawn block. `rough` and the others are numbers or one per pixel, 0 to 1."""

    def __init__(self, rgb, height, rough=0.9, metal=0.0, glow=0.0, through=0.0, alpha=None, relief=1.0):
        self.rgb, self.height, self.alpha, self.relief = np.clip(rgb, 0, 255), np.clip(height, 0, 1), alpha, relief
        full = np.ones((N, N))
        self.rough, self.metal, self.glow, self.through = (full * v for v in (rough, metal, glow, through))


def rock(r, tones, n=7, crack=0.5):
    big, fine = layers(r, 3, 3), layers(r, 10, 2)
    e, _ = stones(r, 9, 1.6, 0.4)
    lines = np.clip(1 - e / 1.3, 0, 1) * (layers(r, 4, 2) > 0.52)
    h = np.clip(0.35 + big * 0.40 + fine * 0.25 - lines * crack * 0.6, 0, 1)
    v = steps(np.clip(big * 0.5 + fine * 0.5 - lines * crack * 0.55 + 0.05, 0, 1), n)
    return ramp(v, *tones), h


STONE = [(97, 97, 100), (113, 113, 115), (125, 125, 126), (135, 135, 135), (145, 145, 143)]


@block("stone")
def stone(r):
    rgb, h = rock(r, STONE)
    return Made(shade(rgb, edge_light(h, 0.25)), h, 0.82 - 0.1 * h, relief=0.8)


def ore(colours, metal, rough, glow=0.0, count=6, size=3.0):
    def draw(r):
        rgb, h = rock(rng("stone"), STONE)
        gem = np.zeros((N, N), int)
        near = np.full((N, N), 9.0)
        pts = []
        while len(pts) < count:
            p = r.random(2) * (N - 8) + 4
            if all(np.hypot(*(p - q)) > 8.5 for q in pts):
                pts.append(p)
        for p in pts:
            for _ in range(3):
                q = p + r.normal(0, 1.7, 2)
                # Angular bits, not balls.
                d = np.abs(X - q[0]) + np.abs(Y - q[1]) * 0.9 + np.maximum(np.abs(X - q[0]), np.abs(Y - q[1])) * 0.4
                near = np.minimum(near, d / size)
        gem = near < 1
        rim = (near >= 1) & (near < 1.45)
        facet = steps(np.clip(1 - near * 0.75 + (layers(r, 12, 1) - 0.5) * 0.5, 0, 1), 4)
        out = shade(rgb, edge_light(h, 0.25))
        out[rim] *= 0.72
        out[gem] = ramp(facet, *colours)[gem]
        height = np.where(gem, 0.72 + 0.28 * facet, np.where(rim, h * 0.55, h * 0.8))
        return Made(out, height, np.where(gem, rough, 0.8), np.where(gem, metal, 0), np.where(gem, glow * facet, 0), relief=1.0)
    return draw


block("coal_ore")(ore([(28, 28, 31), (42, 42, 46), (62, 62, 68), (84, 84, 92)], 0, 0.35))
block("iron_ore")(ore([(140, 102, 80), (178, 136, 110), (216, 175, 147), (238, 208, 186)], 1, 0.42))
block("gold_ore")(ore([(186, 128, 22), (232, 178, 44), (252, 214, 82), (255, 242, 164)], 1, 0.25))
block("diamond_ore")(ore([(38, 150, 150), (74, 206, 204), (132, 238, 232), (214, 255, 250)], 0, 0.08, 0.10))
block("redstone_ore")(ore([(110, 6, 6), (176, 14, 12), (232, 38, 28), (255, 116, 92)], 0, 0.3, 0.55))
block("emerald_ore")(ore([(10, 112, 52), (24, 168, 84), (62, 220, 126), (176, 255, 206)], 0, 0.08, 0.08, 5))
block("lapis_ore")(ore([(22, 48, 128), (36, 74, 172), (62, 108, 212), (126, 164, 240)], 0, 0.35))


def cobbles(r, tones, count=11):
    e, who = stones(r, count, 1.15, 0.9)
    tone = r.random(count)[who]
    dome = np.clip(e / 5.0, 0, 1) ** 0.6
    rub = layers(r, 7, 2)
    h = np.clip(dome * (0.72 + 0.22 * tone) + (rub - 0.5) * 0.16, 0, 1)
    gap = e < 1.15
    v = steps(np.clip(0.18 + tone * 0.40 + rub * 0.24 + dome * 0.18, 0, 1), 7)
    rgb = shade(ramp(v, *tones), edge_light(blur(h), 0.55))
    rgb[gap] = np.array(tones[0]) * 0.62
    return rgb, np.where(gap, 0.02, h), gap


@block("cobblestone")
def cobblestone(r):
    rgb, h, gap = cobbles(r, [(92, 92, 95), (112, 112, 114), (130, 130, 131), (148, 148, 147), (166, 166, 163)])
    return Made(rgb, h, np.where(gap, 0.97, 0.78), relief=1.6)


@block("mossy_cobblestone", "cobblestone_mossy")
def mossy(r):
    rgb, h, gap = cobbles(rng("cobblestone"), [(92, 92, 95), (112, 112, 114), (130, 130, 131), (148, 148, 147), (166, 166, 163)])
    moss = (layers(r, 4, 3) + (1 - h) * 0.28) > 0.72
    green = ramp(steps(layers(r, 12, 2), 5), (58, 78, 34), (82, 106, 46), (110, 136, 62), (132, 158, 78))
    rgb[moss] = green[moss]
    return Made(rgb, np.where(moss, h * 0.7 + 0.25 * layers(r, 14, 1), h), np.where(moss, 0.98, 0.8), through=np.where(moss, 0.3, 0), relief=1.5)


def bricks(rows, cols, gap=1):
    """Which brick each pixel is in, and how far it is from its edge."""
    high, wide = N // rows, N // cols
    row = (Y // high).astype(int)
    x = (X + (row % 2) * (wide // 2)) % N
    col = (x // wide).astype(int)
    from_edge = np.minimum(np.minimum(x % wide, wide - gap - 1 - x % wide), np.minimum(Y % high, high - gap - 1 - Y % high))
    return row * cols + col, from_edge


@block("stone_bricks", "stonebrick")
def stone_bricks(r):
    who, e = bricks(2, 2, 2)
    tone = r.random(8)[who]
    rub, fine = layers(r, 5, 3), layers(r, 14, 1)
    joint = e < 0
    chips = (e < 1.5) & (layers(r, 9, 1) > 0.76)
    h = np.clip(np.clip((e + 1) / 3, 0, 1) * 0.72 + rub * 0.2 + tone * 0.08 - chips * 0.35, 0, 1)
    v = steps(np.clip(0.30 + tone * 0.18 + rub * 0.30 + fine * 0.14, 0, 1), 7)
    rgb = shade(ramp(v, *STONE), np.where(e == 0, edge_light(h, 0.55), edge_light(h, 0.2)))
    rgb[joint] = (76, 76, 79)
    return Made(rgb, np.where(joint, 0.0, h), np.where(joint, 0.95, 0.62 + 0.2 * rub), relief=1.5)


@block("smooth_stone", "stone_slab_top")
def smooth_stone(r):
    e = np.minimum(np.minimum(X, N - 1 - X), np.minimum(Y, N - 1 - Y))
    v = steps(0.45 + 0.4 * layers(r, 6, 3), 6)
    rgb = ramp(v, (140, 140, 142), (156, 156, 157), (168, 168, 168), (178, 178, 177))
    rgb[e < 1] = (120, 120, 123)
    return Made(rgb, np.where(e < 1, 0.1, 0.8 + 0.1 * v), 0.34, relief=0.7)


@block("polished_andesite", "stone_andesite_smooth")
def polished_andesite(r):
    e = np.minimum(np.minimum(X, N - 1 - X), np.minimum(Y, N - 1 - Y))
    v = steps(layers(r, 8, 3), 6)
    rgb = ramp(v, (112, 114, 113), (128, 131, 130), (139, 142, 140), (154, 157, 153))
    rgb[(layers(r, 16, 1) > 0.86)] = (174, 176, 170)
    rgb[e < 1] = (102, 104, 104)
    return Made(rgb, np.where(e < 1, 0.1, 0.85), 0.18, relief=0.8)


@block("bricks", "brick")
def red_bricks(r):
    who, e = bricks(4, 2, 1)
    tone = r.random(16)[who]
    rub = layers(r, 12, 2)
    joint = e < 0
    v = steps(np.clip(tone * 0.6 + rub * 0.4, 0, 1), 6)
    h = np.clip(np.clip((e + 1) / 2, 0, 1) * 0.75 + rub * 0.25, 0, 1)
    rgb = shade(ramp(v, (122, 62, 48), (144, 78, 62), (164, 92, 74), (182, 112, 92)), edge_light(h, 0.35))
    rgb[joint] = ramp(steps(rub, 3), (150, 142, 134), (166, 158, 149))[joint]
    return Made(rgb, np.where(joint, 0.05, h), np.where(joint, 0.95, 0.72), relief=1.5)


DIRT = [(88, 60, 40), (108, 75, 51), (128, 91, 63), (146, 107, 76), (166, 126, 92)]


def soil(r):
    big, fine = layers(r, 5, 3), layers(r, 16, 1)
    v = steps(np.clip(big * 0.62 + fine * 0.38, 0, 1), 7)
    h = big * 0.6 + fine * 0.3
    rgb = ramp(v, *DIRT)
    e, who = stones(r, 26, 1.0, 0.7)
    pebble = (r.random(26)[who] > 0.78) & (e > 1.0)
    rgb[pebble] = ramp(np.clip(e / 5, 0, 1), (122, 112, 102), (156, 146, 134))[pebble]
    return shade(rgb, edge_light(h, 0.25)), np.where(pebble, 0.9, h)


@block("dirt")
def dirt(r):
    rgb, h = soil(r)
    return Made(rgb, h, 0.97, relief=1.1)


def blades(r, low, high, count=150):
    """Grass from above: short strokes over each other, light where they are on top. Grey: the
    game colours it by the biome."""
    v, h = np.full((N, N), low, float), np.zeros((N, N))
    for i in range(count):
        x, y, a = r.random() * N, r.random() * N, r.random() * np.pi * 2
        top = i / count
        long_ = r.integers(3, 6)
        for k in range(long_):
            px, py = int(x + np.cos(a) * k) % N, int(y + np.sin(a) * k) % N
            v[py, px] = low + (high - low) * np.clip(top * 0.75 + 0.25 * k / long_ + r.normal(0, 0.05), 0, 1)
            h[py, px] = top * 0.7 + 0.3 * k / long_
    return v, h


@block("grass_block_top", "grass_top")
def grass_top(r):
    v, h = blades(r, 108, 186)
    v = 108 + steps((v - 108) / 78, 7) * 78
    return Made(np.repeat(v[..., None], 3, 2), h, 0.88, through=0.55, relief=1.2)


def side_edge(r):
    """How far the grass hangs down the side of its block."""
    down = 5 + np.round(3.5 * noise(r, 8)[0] + 2.5 * r.random(N))
    return down[None, :].repeat(N, 0)


@block("grass_block_side")
def grass_side(r):
    rgb, h = soil(rng("dirt"))
    down = side_edge(rng("grass_edge"))
    under = (Y >= down) & (Y < down + 2)
    rgb[under] *= 0.70
    hidden = Y < down
    rgb[hidden] = np.array((104, 78, 50)) * 0.9
    return Made(rgb, np.where(hidden, 0.85, h * 0.8), 0.95, relief=1.1)


@block("grass_block_side_overlay")
def grass_overlay(r):
    v, h = blades(r, 100, 182, 170)
    down = side_edge(rng("grass_edge"))
    shown_ = Y < down
    v = v * np.clip(1.05 - 0.04 * Y, 0.75, 1.05)
    return Made(np.repeat(v[..., None], 3, 2), h, 0.88, through=0.5, alpha=shown_ * 255.0)


@block("dirt_path_top", "grass_path_top")
def path_top(r):
    big, fine = layers(r, 4, 3), layers(r, 16, 1)
    v = steps(np.clip(big * 0.6 + fine * 0.4, 0, 1), 7)
    rgb = ramp(v, (122, 98, 54), (140, 114, 62), (154, 128, 74), (170, 144, 88), (186, 162, 106))
    return Made(shade(rgb, edge_light(big, 0.2)), big * 0.6 + fine * 0.3, 0.95)


@block("sand")
def sand(r):
    # Ripples the wind left.
    bend = noise(r, 2) * 5 + noise(r, 4) * 2
    ripple = 0.5 + 0.5 * np.sin((Y + bend) * 2 * np.pi * 4 / N)
    grain = layers(r, 16, 2)
    v = steps(np.clip(ripple * 0.40 + grain * 0.5 + 0.05, 0, 1), 7)
    rgb = ramp(v, (202, 186, 138), (212, 199, 153), (220, 209, 165), (228, 218, 178), (236, 228, 192))
    return Made(rgb, ripple * 0.7 + grain * 0.3, 0.9 - 0.12 * (grain > 0.85), relief=0.7)


@block("gravel")
def gravel(r):
    e, who = stones(r, 34, 1.0, 0.8)
    tone = r.random(34)
    dome = np.clip(e / 3.2, 0, 1) ** 0.7
    kinds = np.array([(118, 114, 112), (142, 138, 137), (128, 118, 110), (160, 155, 152), (104, 101, 103)], float)
    rgb = kinds[(tone * 4.99).astype(int)][who] * (0.80 + 0.28 * steps(dome, 4))[..., None]
    h = dome * (0.6 + 0.4 * tone[who])
    rgb = shade(rgb, edge_light(blur(h), 0.45))
    rgb[e < 0.8] *= 0.62
    return Made(rgb, h, 0.85, relief=1.6)


def planks(tones):
    def draw(r):
        row = (Y // 8).astype(int)
        shift = np.array([0, 18, 7, 26])[row]
        x = (X + shift) % N
        tone = r.random(4)[row]
        grain = np.zeros((N, N))
        for k in range(4):
            lines = noise(rng(f"{tones[0]}{k}"), 3, 32)
            grain = np.where(row == k, lines, grain)
        wave = 0.5 + 0.5 * np.sin((Y % 8) * 1.7 + np.sin(x * 2 * np.pi / N) * 1.6 + tone * 9)
        joint = (Y % 8 == 7) | (x == 0)
        nail = ((x == 2) | (x == N - 2)) & ((Y % 8 == 2) | (Y % 8 == 5))
        v = steps(np.clip(0.18 + grain * 0.42 + wave * 0.18 + tone * 0.22, 0, 1), 7)
        rgb = ramp(v, *tones)
        rgb[Y % 8 == 0] *= 1.07
        rgb[joint] *= 0.62
        rgb[nail] = np.array(tones[0]) * 0.72
        h = np.where(joint, 0.0, 0.66 + 0.26 * grain + 0.08 * tone - 0.3 * nail)
        return Made(rgb, h, np.where(joint, 0.95, 0.66 + 0.14 * grain), relief=1.1)
    return draw


block("oak_planks", "planks_oak")(planks([(126, 98, 55), (148, 118, 69), (164, 133, 80), (180, 149, 94), (194, 164, 108)]))
block("spruce_planks", "planks_spruce")(planks([(84, 60, 34), (101, 74, 43), (115, 86, 50), (130, 98, 59), (144, 111, 70)]))
block("birch_planks", "planks_birch")(planks([(164, 147, 100), (182, 166, 114), (194, 179, 124), (206, 192, 138), (218, 206, 154)]))


def bark(tones, knots=2):
    def draw(r):
        bend = np.sin(Y * 2 * np.pi / N) * 1.3 + (noise(r, 4) - 0.5) * 2.5
        ridge = noise(r, 9, 3)
        lines = 0.5 + 0.5 * np.cos((X + bend) * 2 * np.pi * 6 / N)
        broken = noise(r, 6, 5)
        h = np.clip(lines * 0.6 + ridge * 0.4 - (broken < 0.2) * 0.3, 0, 1)
        v = steps(np.clip(h * 0.75 + layers(r, 16, 1) * 0.25, 0, 1), 7)
        rgb = shade(ramp(v, *tones), edge_light(blur(h), 0.3))
        return Made(rgb, h, 0.94, relief=2.0)
    return draw


OAK_BARK = [(62, 47, 27), (80, 62, 36), (101, 80, 48), (121, 97, 59), (142, 116, 74)]
SPRUCE_BARK = [(34, 21, 10), (46, 30, 15), (59, 39, 20), (72, 49, 27), (88, 62, 36)]
block("oak_log", "log_oak")(bark(OAK_BARK))
block("spruce_log", "log_spruce")(bark(SPRUCE_BARK))


@block("birch_log", "log_birch")
def birch_log(r):
    v = steps(0.4 + 0.6 * layers(r, 5, 3), 6)
    rgb = ramp(v, (190, 190, 182), (208, 208, 201), (222, 222, 216), (234, 234, 229))
    h = np.full((N, N), 0.8) + 0.1 * v
    for _ in range(9):
        x, y, w = r.integers(0, N), r.integers(0, N), r.integers(3, 9)
        for k in range(w):
            px = (x + k) % N
            rgb[y, px] = (52, 50, 46)
            h[y, px] = 0.2
            if 0 < k < w - 1 and w > 5:
                rgb[(y + 1) % N, px] = (88, 85, 78)
                h[(y + 1) % N, px] = 0.4
    return Made(rgb, h, 0.75, relief=1.1)


def log_top(tones, rim):
    def draw(r):
        x, y = X - (N - 1) / 2, Y - (N - 1) / 2
        square = np.maximum(np.abs(x), np.abs(y))
        far = square * 0.45 + np.hypot(x, y) * 0.55 + (noise(r, 4) - 0.5) * 1.6
        ring = 0.5 + 0.5 * np.cos(far * 2 * np.pi / 3.1)
        crack = (np.abs(np.arctan2(y, x) - 0.8) < 0.07) & (far < 11) & (far > 2)
        v = steps(np.clip(0.18 + ring * 0.5 + layers(r, 14, 1) * 0.25 + (far < 2) * -0.2, 0, 1), 7)
        rgb = ramp(v, *tones)
        rgb[crack] *= 0.65
        edge = square > N / 2 - 3
        dark = ramp(steps(layers(r, 12, 2), 5), *rim)
        rgb[edge] = dark[edge]
        return Made(rgb, np.where(edge, 0.55 + 0.3 * layers(r, 12, 1), 0.7 + 0.2 * ring - 0.4 * crack), np.where(edge, 0.94, 0.78), relief=1.0)
    return draw


block("oak_log_top", "log_oak_top")(log_top([(130, 103, 60), (150, 122, 74), (168, 139, 86), (184, 155, 100)], OAK_BARK))
block("spruce_log_top", "log_spruce_top")(log_top([(92, 68, 38), (108, 81, 47), (122, 93, 55), (138, 107, 67)], SPRUCE_BARK))
block("birch_log_top", "log_birch_top")(log_top([(168, 150, 104), (184, 167, 116), (198, 182, 130), (212, 198, 148)], [(150, 150, 144), (200, 200, 194), (226, 226, 220)]))


def leaves(low, high, count, leaf):
    """Leaves in bunches, with holes. Grey: the game colours them."""
    def draw(r):
        v, h, a = np.zeros((N, N)), np.zeros((N, N)), np.zeros((N, N))
        for i in range(count):
            cx, cy, turn = r.random() * N, r.random() * N, r.random() * np.pi
            top = i / count
            dx, dy = (X - cx + N / 2) % N - N / 2, (Y - cy + N / 2) % N - N / 2
            u, w = dx * np.cos(turn) + dy * np.sin(turn), -dx * np.sin(turn) + dy * np.cos(turn)
            inside = (np.abs(u) / leaf + (np.abs(w) / (leaf * 0.52)) ** 1.4) < 1
            rib = np.abs(w) < 0.5
            tone = top * 0.66 + 0.34 * np.clip(0.5 - dy / leaf * 0.5, 0, 1) - rib * 0.14
            v = np.where(inside, tone, v)
            h = np.where(inside, top * 0.8 + 0.2 * (1 - np.abs(w) / leaf), h)
            a = np.where(inside, 255, a)
        g = low + steps(np.clip(v, 0, 1), 7) * (high - low)
        return Made(np.repeat(g[..., None], 3, 2), h, 0.62, through=0.8, alpha=a, relief=1.3)
    return draw


block("oak_leaves", "leaves_oak")(leaves(72, 192, 74, 4.4))
block("spruce_leaves", "leaves_spruce")(leaves(66, 172, 118, 3.4))
block("birch_leaves", "leaves_birch")(leaves(84, 202, 84, 4.0))


def metal_block(tones, rough, rows=1, bolts=True):
    def draw(r):
        e = np.minimum(np.minimum(X, N - 1 - X), np.minimum(Y % (N // rows), N // rows - 1 - Y % (N // rows)))
        brushed = noise(r, 5, 32) * 0.6 + noise(r, 9, 32) * 0.4
        slope = 1 - (X + Y) / (2 * N)
        v = steps(np.clip(0.30 + brushed * 0.25 + slope * 0.35, 0, 1), 8)
        rgb = ramp(v, *tones)
        lip, groove = e < 1, (e >= 2) & (e < 3)
        rgb[lip] = np.array(tones[0]) * 0.86
        rgb[(e >= 1) & (e < 2)] = tones[-1]
        rgb[groove] = np.array(tones[0]) * 0.95
        h = np.where(lip, 0.35, np.where(e < 2, 0.95, np.where(groove, 0.45, 0.78)))
        if bolts:
            for cx, cy in ((5.5, 5.5), (N - 6.5, 5.5), (5.5, N - 6.5), (N - 6.5, N - 6.5)):
                d = np.hypot(X - cx, Y - cy)
                rgb[d < 1.7] = tones[-1]
                rgb[(d >= 1.7) & (d < 2.6)] = np.array(tones[0]) * 0.8
                h = np.where(d < 1.7, 1.0, np.where(d < 2.6, 0.5, h))
        return Made(rgb, h, np.where(groove | lip, rough + 0.25, rough + 0.12 * (brushed - 0.5)), 1.0, relief=1.0)
    return draw


block("iron_block")(metal_block([(176, 178, 182), (204, 206, 208), (222, 223, 224), (240, 241, 241)], 0.26))
block("gold_block")(metal_block([(214, 152, 30), (240, 188, 48), (252, 214, 82), (255, 238, 150)], 0.16, bolts=False))
block("copper_block")(metal_block([(158, 82, 58), (186, 102, 74), (206, 122, 92), (228, 150, 118)], 0.30, rows=2, bolts=False))


@block("diamond_block")
def diamond_block(r):
    e = np.minimum(np.minimum(X, N - 1 - X), np.minimum(Y, N - 1 - Y))
    facet = np.abs(((X + Y) % 16) - 8) / 8 * 0.5 + np.abs(((X - Y) % 16) - 8) / 8 * 0.5
    v = steps(facet * 0.8 + 0.2 * layers(r, 6, 1), 6)
    rgb = ramp(v, (62, 184, 182), (96, 220, 216), (142, 240, 234), (206, 255, 250))
    rgb[e < 1] = (40, 150, 152)
    return Made(rgb, np.where(e < 1, 0.2, 0.5 + 0.5 * facet), 0.06, glow=0.04, relief=0.9)


@block("glowstone")
def glowstone(r):
    e, who = stones(r, 13, 1.0, 0.8)
    tone = r.random(13)[who]
    v = steps(np.clip(np.clip(e / 5, 0, 1) * 0.55 + tone * 0.3 + layers(r, 10, 1) * 0.15, 0, 1), 7)
    rgb = ramp(v, (112, 72, 34), (172, 118, 54), (222, 170, 88), (250, 218, 140), (255, 246, 204))
    return Made(rgb, np.clip(e / 5, 0, 1), 0.5, glow=0.25 + 0.75 * v, relief=1.2)


@block("glass")
def glass(r):
    e = np.minimum(np.minimum(X, N - 1 - X), np.minimum(Y, N - 1 - Y))
    a = np.where(e < 1, 235.0, np.where(e < 2, 120.0, 0.0))
    d = X + Y
    streak = ((d > 13) & (d < 17) & (X > 3) & (Y > 3)) | ((d > 19) & (d < 21) & (X > 4) & (Y > 4)) | ((d > 42) & (d < 45) & (X < 28) & (Y < 28))
    a = np.where(streak & (e > 2), 90.0, a)
    rgb = np.where((e < 1)[..., None], (196, 220, 226), (232, 246, 250))
    return Made(rgb, np.where(e < 2, 1.0, 0.5), 0.04, alpha=a, relief=0.6)


def save(name, bedrock, m):
    def png(suffix, *channels):
        a = np.clip(np.round(np.stack(np.broadcast_arrays(*channels), -1)), 0, 255).astype(np.uint8)
        Image.fromarray(a[..., 0] if a.shape[2] == 1 else a).save(OUT / f"{name}{suffix}.png", optimize=True)

    if m.alpha is None:
        png("", *np.moveaxis(m.rgb, 2, 0))
    else:
        # Holes have a colour too: with fast graphics the game fills them in, and far away it mixes
        # them with what is next to them.
        clear = (m.alpha < 1)[..., None]
        usual = m.rgb[m.alpha >= 1].mean(0) if (m.alpha >= 1).any() else m.rgb.mean((0, 1))
        png("", *np.moveaxis(np.where(clear, usual * 0.62, m.rgb), 2, 0), m.alpha)
    h = m.height
    soft = blur(h, 1) * 0.5 + h * 0.5
    # Green points down the picture, as labPBR has it.
    dx = (np.roll(soft, -1, 1) - np.roll(soft, 1, 1)) * 1.25 * m.relief
    dy = (np.roll(soft, -1, 0) - np.roll(soft, 1, 0)) * 1.25 * m.relief
    long_ = np.sqrt(dx * dx + dy * dy + 1)
    corner = np.clip(1 - (blur(h, 6) - h) * 0.9, 0.45, 1)
    png("_n", -dx / long_ * 127.5 + 127.5, -dy / long_ * 127.5 + 127.5, corner * 255, 1 + h * 254)
    # (Reflectance: 4 in 100 for all but metal, whose own colour it is.)
    png("_s", (1 - np.clip(m.rough, 0, 1)) * 255, np.where(m.metal > 0.5, 255, 10),
        np.where(m.through > 0, 65 + m.through * 190, 0), np.where(m.glow > 0, m.glow * 254, 255))
    if not name.startswith("grass_block_side"):
        flat = 0.5 + (h - h.mean()) * 0.5 * min(m.relief, 1.6)
        png("_h", flat * 255)
        png("_m", m.metal * 255, m.glow * 255, m.rough * 255, m.through * 255)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for old in OUT.glob("*.png"):
        old.unlink()
    names = []
    for name, (draw, bedrock) in BLOCKS.items():
        save(name, bedrock, draw(rng(name)))
        names.append(f"{name} {bedrock}")
    (OUT / "blocks.txt").write_text("".join(n + "\n" for n in names))
    if len(sys.argv) > 1:
        cols = 8
        rows = -(-len(BLOCKS) // cols)
        sheet = Image.new("RGB", (cols * 200, rows * 200), (40, 44, 52))
        for i, name in enumerate(BLOCKS):
            im = Image.open(OUT / f"{name}.png").convert("RGBA")
            four = Image.new("RGBA", (64, 64))
            for k in range(4):
                four.paste(im, (k % 2 * 32, k // 2 * 32))
            four = four.resize((192, 192), Image.NEAREST)
            sheet.paste(four, (i % cols * 200 + 4, i // cols * 200 + 4), four)
        sheet.save(sys.argv[1])
    print(f"{len(BLOCKS)} blocks")


main()
