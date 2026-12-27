#!/usr/bin/env python3
"""Makes the animations of the Armsmaster plugin: plugins/armsmaster/assets/*.animation.json
and plugins/armsmaster/src/moves.rs.

    python3 tools/armsmaster/gen_moves.py

A move is a handful of poses. A pose says where the arm and the blade point, as directions
(yaw: 0 ahead, 90 to the right; pitch: 90 up), and the turns of the body; the file gets the
bones' turns, worked out for every twentieth of a second.
"""
import json
import math
from pathlib import Path

OUT = Path(__file__).resolve().parents[2] / "plugins/armsmaster/assets"
STEP = 0.05

# ---------- turns, in the frame of the game's models: x to the left, y down, z to the back ----------


def mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]


def turned(m, v):
    return [sum(m[i][k] * v[k] for k in range(3)) for i in range(3)]


def flip(m):
    return [list(r) for r in zip(*m)]


def euler(x, y, z):
    (sx, cx), (sy, cy), (sz, cz) = ((math.sin(math.radians(a)), math.cos(math.radians(a))) for a in (x, y, z))
    rx = [[1, 0, 0], [0, cx, -sx], [0, sx, cx]]
    ry = [[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]]
    rz = [[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]]
    return mul(rz, mul(ry, rx))


def degrees(m):
    y = math.asin(max(-1, min(1, -m[2][0])))
    if math.cos(y) > 1e-4:
        x, z = math.atan2(m[2][1], m[2][2]), math.atan2(m[1][0], m[0][0])
    else:
        x, z = math.atan2(-m[1][2], m[1][1]), 0.0
    return [math.degrees(a) for a in (x, y, z)]


def near(d, last):
    """The same turn, written with the angles nearest to the last ones."""
    if last is None:
        return d
    x, y, z = d
    best = None
    for c in ([x, y, z], [x + 180, 180 - y, z + 180]):
        c = [a + 360 * round((l - a) / 360) for a, l in zip(c, last)]
        far = sum(abs(a - l) for a, l in zip(c, last))
        if best is None or far < best[0]:
            best = (far, c)
    return best[1]


def way(yaw, pitch):
    y, p = math.radians(yaw), math.radians(pitch)
    return [-math.sin(y) * math.cos(p), -math.sin(p), -math.cos(y) * math.cos(p)]


def unit(v):
    d = math.sqrt(sum(a * a for a in v)) or 1
    return [a / d for a in v]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def frame(main, side):
    """The turn whose first way is `main`, and whose second lies towards `side`."""
    a = unit(main)
    b = [s - dot(side, a) * m for s, m in zip(side, a)]
    if dot(b, b) < 1e-4:
        b = cross(a, [1, 0, 0])
    b = unit(b)
    return flip([a, b, cross(a, b)])


def quat(m):
    w = math.sqrt(max(0, 1 + m[0][0] + m[1][1] + m[2][2])) / 2
    x = math.copysign(math.sqrt(max(0, 1 + m[0][0] - m[1][1] - m[2][2])) / 2, m[2][1] - m[1][2])
    y = math.copysign(math.sqrt(max(0, 1 - m[0][0] + m[1][1] - m[2][2])) / 2, m[0][2] - m[2][0])
    z = math.copysign(math.sqrt(max(0, 1 - m[0][0] - m[1][1] + m[2][2])) / 2, m[1][0] - m[0][1])
    return [w, x, y, z]


def unquat(q):
    w, x, y, z = unit(q)
    return [
        [1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)],
        [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)],
        [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)],
    ]


def between(a, b, k):
    p, q = quat(a), quat(b)
    d = dot(p, q)
    if d < 0:
        q, d = [-v for v in q], -d
    if d > 0.9995:
        return unquat([x + (y - x) * k for x, y in zip(p, q)])
    o = math.acos(min(d, 1))
    s = math.sin(o)
    return unquat([(math.sin((1 - k) * o) * x + math.sin(k * o) * y) / s for x, y in zip(p, q)])


# ---------- poses ----------

ARM = frame([0, 1, 0], [0, 0, -1])  # An arm that hangs, with the blade ahead.
VIEW = frame([0, -0.94, -0.34], [0, 0.34, -0.94])  # The blade in the player's own eyes.
REST = dict(waist=(0, 0, 0), arm=(20, -70), blade=(0, 10), left=None, grip=None, root=(0, 0), turn=(0, 0, 0), legs=None, look=0.8, own=(0, 70, 0, -20), at=(0, 0, 0), ease="io")
EASE = {"io": lambda k: k * k * (3 - 2 * k), "in": lambda k: k * k, "out": lambda k: 1 - (1 - k) ** 2, "line": lambda k: k}


def solve(pose):
    """The turns of the bones in a pose."""
    waist = euler(*pose["waist"])
    back = flip(waist)
    arm, blade = way(*pose["arm"]), way(*pose["blade"])
    right = mul(frame(turned(back, arm), turned(back, blade)), flip(ARM))
    out = {"rightArm": right}
    if pose["grip"] is not None:  # The other hand holds on, this far up the shaft.
        hand = [a * 10 + b * pose["grip"] for a, b in zip(turned(back, arm), turned(back, blade))]
        to = [hand[0] - 10, hand[1], hand[2]]
        out["leftArm"] = mul(frame(to, [0, 0, -1] if abs(unit(to)[2]) < 0.9 else [0, -1, 0]), flip(ARM))
    elif pose["left"] is not None:
        to = turned(back, way(*pose["left"]))
        out["leftArm"] = mul(frame(to, [0, 0, -1] if abs(to[2]) < 0.9 else [0, -1, 0]), flip(ARM))
    out["view"] = mul(frame(way(*pose["own"][:2]), way(*pose["own"][2:])), flip(VIEW))
    return out


def move(length, *poses, loop=False, bones=None):
    """`poses`: (when, 0 to 1, {what differs from the pose before})."""
    keys, now = [], dict(REST)
    for when, change in poses:
        now = {**now, "ease": "io", **change}
        keys.append((when * length, now, solve(now)))
    times = sorted({round(k[0], 3) for k in keys} | {round(i * STEP, 3) for i in range(int(length / STEP) + 1)})
    times = [t for i, t in enumerate(times) if i == 0 or i == len(times) - 1 or t in {round(k[0], 3) for k in keys} or min(abs(t - k[0]) for k in keys) > 0.02]
    turns, places, last = {}, {}, {}

    def put(where, bone, t, v):
        where.setdefault(bone, []).append((t, [round(a, 1) + 0.0 for a in v]))

    for t in times:
        i = max(j for j in range(len(keys)) if keys[j][0] <= t + 1e-6)
        a, b = keys[i], keys[min(i + 1, len(keys) - 1)]
        k = EASE[b[1]["ease"]]((t - a[0]) / (b[0] - a[0])) if b[0] > a[0] else 0
        mix = lambda n: [x + (y - x) * k for x, y in zip(a[1][n], b[1][n])]
        for bone in b[2]:
            m = between(a[2].get(bone, b[2][bone]), b[2][bone], k)
            last[bone] = near(degrees(m), last.get(bone))
            put(turns, bone, t, last[bone])
        waist = mix("waist")
        put(turns, "waist", t, waist)
        look = a[1]["look"] + (b[1]["look"] - a[1]["look"]) * k
        put(turns, "head", t, [-waist[0] * look, -waist[1] * look, 0])
        put(turns, "root", t, mix("turn"))
        root = mix("root")
        put(places, "root", t, [0, root[1], -root[0]])
        x, y, z = mix("at")
        put(places, "view", t, [-x, y, -z])
        if b[1]["legs"]:
            legs = [x + (y - x) * k for x, y in zip(a[1]["legs"] or (0, 0), b[1]["legs"])]
            put(turns, "rightLeg", t, [legs[0], 0, 0])
            put(turns, "leftLeg", t, [legs[1], 0, 0])
    out = {}
    for what, all_ in (("rotation", turns), ("position", places)):
        for bone, ks in all_.items():
            if bones and bone not in bones:
                continue
            if all(k[1] == ks[0][1] for k in ks):
                if any(ks[0][1]) or bone.endswith("Arm") or bone == "view":
                    out.setdefault(bone, {})[what] = {"0.0": ks[0][1]}
            else:
                # (What goes on in a straight line needs no word.)
                kept = [k for i, k in enumerate(ks) if i in (0, len(ks) - 1) or any(abs(ks[i - 1][1][c] + (ks[i + 1][1][c] - ks[i - 1][1][c]) * (k[0] - ks[i - 1][0]) / (ks[i + 1][0] - ks[i - 1][0]) - k[1][c]) > 0.4 for c in range(3))]
                out.setdefault(bone, {})[what] = {f"{t:g}" if t else "0.0": v for t, v in kept}
    return {"loop": True, "animation_length": length, "bones": out} if loop else {"animation_length": length, "bones": out}


# ---------- blows ----------
# n: seconds; g: how far up the shaft the other hand holds (None: it does not).


def right_to_left(n, g=None, low=0, wide=1.0):
    return move(
        n,
        (0.0, dict(waist=(0, 38 * wide, 0), arm=(75, 10 - low), blade=(150, 35), grip=g, own=(60, 40, -60, 20), at=(4, 5, 0))),
        (0.12, dict(waist=(0, 48 * wide, 0), arm=(95, 14 - low), blade=(175, 30), own=(80, 25, -20, 10), at=(6, 6, 2))),
        (0.3, dict(waist=(4, 10 * wide, 0), arm=(45, 0 - low), blade=(50, 8), root=(1, 0), own=(35, 15, -60, 0), at=(0, 5, -3), ease="in")),
        (0.42, dict(waist=(6, -30 * wide, 0), arm=(-10, -8 - low), blade=(-60, 0), root=(1.5, 0), own=(-40, 5, -120, 0), at=(-7, 4, -4), ease="line")),
        (0.62, dict(waist=(6, -48 * wide, 0), arm=(-55, -18 - low), blade=(-130, -8), own=(-95, -5, -170, 0), at=(-13, 2, -1), ease="out")),
        (1.0, dict(waist=(0, -10, 0), arm=(0, -50), blade=(-40, 10), root=(0, 0), own=(-20, 60, 0, -20), at=(-2, -4, 0))),
    )


def left_to_right(n, g=None, low=0, wide=1.0):
    return move(
        n,
        (0.0, dict(waist=(4, -40 * wide, 0), arm=(-45, 5 - low), blade=(-120, 20), grip=g, own=(-70, 25, 60, 10), at=(-11, 4, 0))),
        (0.12, dict(waist=(4, -52 * wide, 0), arm=(-62, 8 - low), blade=(-145, 18), own=(-90, 15, 0, 10), at=(-13, 5, 2))),
        (0.3, dict(waist=(6, -16 * wide, 0), arm=(-18, 0 - low), blade=(-45, 8), root=(1, 0), own=(-30, 12, 60, 0), at=(-6, 4, -4), ease="in")),
        (0.42, dict(waist=(4, 22 * wide, 0), arm=(25, -4 - low), blade=(70, 2), root=(1.5, 0), own=(25, 5, 110, 0), at=(1, 4, -4), ease="line")),
        (0.62, dict(waist=(0, 45 * wide, 0), arm=(75, -10 - low), blade=(140, -4), own=(80, 0, 160, 0), at=(8, 3, 0), ease="out")),
        (1.0, dict(waist=(0, 10, 0), arm=(30, -50), blade=(30, 10), root=(0, 0), own=(10, 60, 0, -20), at=(2, -4, 0))),
    )


def overhead(n, g=None, deep=1.0):
    return move(
        n,
        (0.0, dict(waist=(-10, 14, 0), arm=(20, 80), blade=(180, 45), grip=g, own=(10, 100, 0, 10), at=(-1, 5, 2))),
        (0.2, dict(waist=(-18, 18, 0), arm=(25, 105), blade=(180, 5), root=(0, 1), own=(5, 125, 0, 40), at=(-2, 8, 4))),
        (0.48, dict(waist=(30 * deep, -10, 0), arm=(-6, -25), blade=(-4, -12), root=(2.5, -1), own=(-8, -5, 0, -90), at=(-5, -1, -6), ease="in")),
        (0.62, dict(waist=(34 * deep, -12, 0), arm=(-8, -38), blade=(-5, -26), root=(2.5, -1), own=(-10, -18, 0, -90), at=(-5, -3, -6), ease="out")),
        (1.0, dict(waist=(0, 0, 0), arm=(15, -60), blade=(0, 10), root=(0, 0), own=(0, 60, 0, -30), at=(0, -4, 0))),
    )


def rising(n, g=None):
    return move(
        n,
        (0.0, dict(waist=(16, 40, 0), arm=(60, -60), blade=(140, -40), grip=g, own=(50, -30, 0, 60), at=(5, -4, 1))),
        (0.14, dict(waist=(20, 48, 0), arm=(80, -58), blade=(165, -45), root=(0, -1.5), own=(70, -45, 0, 40), at=(6, -6, 2))),
        (0.46, dict(waist=(-6, -26, 0), arm=(-15, 45), blade=(-40, 80), root=(1.5, 0.5), own=(-30, 60, -60, 50), at=(-6, 5, -4), ease="in")),
        (0.64, dict(waist=(-12, -38, 0), arm=(-35, 80), blade=(-150, 60), root=(1.5, 0.5), own=(-60, 95, 0, 80), at=(-9, 8, -2), ease="out")),
        (1.0, dict(waist=(0, 0, 0), arm=(10, -50), blade=(0, 20), root=(0, 0), own=(0, 65, 0, -20), at=(0, -4, 0))),
    )


def stab(n, g=None, far=1.0):
    return move(
        n,
        (0.0, dict(waist=(0, 42, 0), arm=(150, -45), blade=(5, 5), grip=g, root=(-1, 0), own=(0, 10, 0, -80), at=(1, 1, 5))),
        (0.18, dict(waist=(0, 55, 0), arm=(165, -40), blade=(4, 4), root=(-1.5, 0), own=(2, 6, 0, -84), at=(2, 1, 8))),
        (0.4, dict(waist=(8, -36, 0), arm=(-4, -4), blade=(0, 4), root=(3 * far, -0.5), own=(-6, 3, 0, -87), at=(-6, 3, -12 * far), ease="in")),
        (0.58, dict(waist=(8, -40, 0), arm=(-5, -4), blade=(0, 3), root=(3 * far, -0.5), own=(-6, 2, 0, -88), at=(-6, 3, -13 * far))),
        (1.0, dict(waist=(0, 0, 0), arm=(20, -60), blade=(0, 10), root=(0, 0), own=(0, 60, 0, -30), at=(0, -2, 0))),
    )


def off_hand(n):
    """The left one's turn: a blow with the other claw."""
    return move(
        n,
        (0.0, dict(waist=(0, -34, 0), left=(-120, -35), arm=(25, -25), blade=(-20, 40), own=(-20, 60, 0, -20), at=(0, -2, 1))),
        (0.18, dict(waist=(0, -44, 0), left=(-150, -30), own=(-20, 55, 0, -20), at=(1, -3, 2))),
        (0.42, dict(waist=(8, 40, 0), left=(8, 0), arm=(70, -40), root=(2, 0), own=(10, 60, 0, -20), at=(4, -4, 4), ease="in")),
        (0.6, dict(waist=(8, 46, 0), left=(14, -2), root=(2, 0))),
        (1.0, dict(waist=(0, 0, 0), left=(-20, -65), arm=(20, -65), blade=(0, 10), root=(0, 0), own=(0, 70, 0, -20), at=(0, 0, 0))),
    )


def whirl(n, g=None, rounds=1, low=0):
    """Round and round with the blade held out."""
    keys = [(0.0, dict(waist=(0, 40, 0), arm=(80, 0 - low), blade=(150, 10), grip=g, legs=(0, 0), own=(80, 15, -20, 0), at=(5, 2, 0)))]
    keys.append((0.12, dict(waist=(6, 30, 0), arm=(80, -4 - low), blade=(110, 0), root=(0, -1.5), turn=(0, 20, 0), legs=(-18, 18), own=(60, 5, -40, 0), at=(3, 2, -2))))
    keys.append((0.8, dict(waist=(8, 10, 0), arm=(75, -6 - low), blade=(85, 0), root=(0, -1.5), turn=(0, -360 * rounds, 0), legs=(-18, 18), own=(-60, 0, -150, 0), at=(-8, 1, -5), ease="line")))
    keys.append((1.0, dict(waist=(0, 0, 0), arm=(30, -50), blade=(20, 10), root=(0, 0), turn=(0, -360 * rounds, 0), legs=(0, 0), own=(0, 60, 0, -20), at=(0, -2, 0))))
    return move(n, *keys)


def slam(n, g=None):
    """Up, and down on the ground with all there is."""
    return move(
        n,
        (0.0, dict(waist=(10, 10, 0), arm=(30, -30), blade=(60, 40), grip=g, root=(0, -2), legs=(-10, 10), own=(10, 70, 0, -10), at=(0, -3, 0))),
        (0.3, dict(waist=(-28, 10, 0), arm=(15, 100), blade=(180, 10), root=(0, 3), legs=(-55, 25), own=(5, 130, 0, 40), at=(-2, 9, 5), ease="out")),
        (0.42, dict(waist=(-32, 10, 0), arm=(15, 108), blade=(180, 0), root=(0, 4), legs=(-60, 30), own=(5, 135, 0, 45), at=(-2, 10, 5))),
        (0.58, dict(waist=(48, 0, 0), arm=(-4, -40), blade=(0, -20), root=(3, -4), legs=(-45, 35), own=(-8, -25, 0, -90), at=(-5, -4, -8), ease="in")),
        (0.78, dict(waist=(50, 0, 0), arm=(-4, -42), blade=(0, -22), root=(3, -4), legs=(-45, 35), own=(-8, -28, 0, -90), at=(-5, -5, -8))),
        (1.0, dict(waist=(0, 0, 0), arm=(15, -60), blade=(0, 10), root=(0, 0), legs=(0, 0), own=(0, 60, 0, -30), at=(0, -3, 0))),
    )


def dash(n, g=None):
    """Low and straight through."""
    return move(
        n,
        (0.0, dict(waist=(10, 50, 0), arm=(150, -40), blade=(170, 0), grip=g, root=(0, -2), legs=(-30, 40), own=(60, 20, 0, -40), at=(5, -1, 4))),
        (0.18, dict(waist=(20, 58, 0), arm=(160, -40), blade=(175, -5), root=(0, -3), legs=(-55, 50), own=(80, 10, 0, -40), at=(6, -1, 5))),
        (0.42, dict(waist=(24, -40, 0), arm=(-30, -10), blade=(-80, 0), root=(4, -3.5), legs=(-65, 60), own=(-60, 0, -150, 0), at=(-10, 0, -7), ease="in")),
        (0.75, dict(waist=(20, -55, 0), arm=(-60, -14), blade=(-140, -4), root=(3, -3), legs=(-50, 50), own=(-95, 0, -180, 0), at=(-13, 0, -4), ease="out")),
        (1.0, dict(waist=(0, 0, 0), arm=(15, -60), blade=(0, 10), root=(0, 0), legs=(0, 0), own=(0, 60, 0, -30), at=(0, -3, 0))),
    )


def flurry(n, times=3):
    keys = []
    for i in range(times):
        a, b = (i + 0.05) / (times + 0.4), (i + 0.55) / (times + 0.4)
        side = (-1) ** i * 8
        keys.append((a if i else 0.0, dict(waist=(4, 34, 0), arm=(140, -35), blade=(side, 4), left=(-40, -30), root=(0.5, -1), own=(side, 8, 0, -82), at=(1 + side / 6, 1 + i % 2 * 2, 5), ease="out")))
        keys.append((b, dict(waist=(10, -34, 0), arm=(-6 + side, -2 + i % 2 * 12), blade=(side / 2, 6), root=(3, -1), own=(-6 + side / 2, 4, 0, -86), at=(-6, 2 + i % 2 * 3, -11), ease="in")))
    keys.append((1.0, dict(waist=(0, 0, 0), arm=(20, -60), blade=(0, 10), left=(-20, -68), root=(0, 0), own=(0, 60, 0, -30), at=(0, -2, 0))))
    return move(n, *keys)


def lash(n, back=False):
    """The arm goes far back, and the whip follows it."""
    s = -1 if back else 1
    return move(
        n,
        (0.0, dict(waist=(-6, 30 * s, 0), arm=(60 * s, 60), blade=(170, 40), own=(40 * s, 90, 0, 20), at=(2 * s, 4, 2))),
        (0.25, dict(waist=(-12, 44 * s, 0), arm=(110 * s, 70), blade=(180, 10), own=(50 * s, 120, 0, 40), at=(5 * s, 7, 5))),
        (0.5, dict(waist=(16, -26 * s, 0), arm=(-8 * s, 4), blade=(-10 * s, 6), root=(2, 0), own=(-8 * s, 2, 0, -88), at=(-6, 1, -9), ease="in")),
        (0.65, dict(waist=(14, -34 * s, 0), arm=(-22 * s, -12), blade=(-30 * s, -8), root=(2, 0), own=(-16 * s, -8, 0, -88), at=(-7, -1, -8), ease="out")),
        (1.0, dict(waist=(0, 0, 0), arm=(20, -60), blade=(0, 10), root=(0, 0), own=(0, 60, 0, -30), at=(0, -3, 0))),
    )


def twirl(n):
    """The staff goes round in front."""
    keys = [(0.0, dict(waist=(0, 10, 0), arm=(5, 5), blade=(90, 0), left=(-15, 0), own=(90, 0, 0, 90), at=(-7, 5, -6)))]
    for i in range(1, 9):
        a = i * 90
        k = a % 360
        blade = {0: (90, 0), 90: (0, 89), 180: (-90, 0), 270: (0, -89)}[k]
        edge = {0: (0, 89), 90: (-90, 0), 180: (0, -89), 270: (90, 0)}[k]
        keys.append((i / 9.0, dict(blade=blade, own=(*blade, *edge), ease="line", arm=(5 + 6 * math.sin(math.radians(a)), 5))))
    keys.append((1.0, dict(waist=(0, 0, 0), arm=(20, -55), blade=(0, 10), left=(-20, -65), own=(0, 60, 0, -30), at=(0, -2, 0))))
    return move(n, *keys)


def roll(n, side):
    """Over the shoulder: `side` is where to, in degrees from ahead to the right."""
    back = side == 180
    face = 0 if back else side
    out = {b: {"rotation": {}} for b in ("root", "waist", "head", "rightArm", "leftArm", "rightLeg", "leftLeg")}
    out["root"]["position"] = {}
    steps = round(n / STEP)
    for i in range(steps + 1):
        t = i / steps
        tuck = min(1, t / 0.18, (1 - t) / 0.22)
        tuck = tuck * tuck * (3 - 2 * tuck)
        k = max(0, min(1, (t - 0.06) / 0.84))
        a = 360 * (k * k * (3 - 2 * k) * 0.35 + k * 0.65) * (-1 if back else 1)
        rad = math.radians(a)
        high = 12 - 4.5 * tuck  # Where the middle of the body is.
        ahead, up = -12 * math.sin(rad), high - 12 * math.cos(rad)
        f = math.radians(face)
        at = f"{round(i * n / steps, 3):g}" if i else "0.0"
        r = lambda *v: [round(x, 1) + 0.0 for x in v]
        turn = -face * min(1, tuck * 1.6)
        out["root"]["rotation"][at] = r(a, turn, 0)
        out["root"]["position"][at] = r(-math.sin(f) * ahead, up, -math.cos(f) * ahead)
        out["waist"]["rotation"][at] = r(48 * tuck, 0, 0)
        out["head"]["rotation"][at] = r(38 * tuck, 0, 0)
        out["rightArm"]["rotation"][at] = r(-72 * tuck - 5, 0, 14 * tuck)
        out["leftArm"]["rotation"][at] = r(-72 * tuck - 5, 0, -14 * tuck)
        out["rightLeg"]["rotation"][at] = r(-98 * tuck, 0, 4 * tuck)
        out["leftLeg"]["rotation"][at] = r(-88 * tuck, 0, -4 * tuck)
    return {"animation_length": n, "bones": out}


def stance(**pose):
    """How a large weapon is carried."""
    return move(1.0, (0.0, dict(look=0, **pose)), (1.0, {}), loop=True, bones={"rightArm", "leftArm"})


MOVES = {
    "dagger_1": right_to_left(0.32, wide=0.8), "dagger_2": left_to_right(0.32, wide=0.8), "dagger_3": stab(0.36), "dagger_x": dash(0.45),
    "sickle_1": right_to_left(0.36), "sickle_2": rising(0.38), "sickle_3": overhead(0.45), "sickle_x": whirl(0.6, rounds=1),
    "katana_1": right_to_left(0.4, -2), "katana_2": left_to_right(0.4, -2), "katana_3": overhead(0.5, -2), "katana_x": dash(0.55),
    "claymore_1": right_to_left(0.7, -3), "claymore_2": left_to_right(0.7, -3), "claymore_3": overhead(0.8, -3, 1.2), "claymore_x": whirl(0.9, -3, 2),
    "rapier_1": stab(0.36), "rapier_2": left_to_right(0.38, low=5, wide=0.7), "rapier_3": stab(0.45, far=1.3), "rapier_x": flurry(0.8, 5),
    "cutlass_1": right_to_left(0.4), "cutlass_2": left_to_right(0.4), "cutlass_3": rising(0.45), "cutlass_x": flurry(0.65, 3),
    "glaive_1": right_to_left(0.55, 5), "glaive_2": left_to_right(0.55, 5), "glaive_3": whirl(0.65, 5), "glaive_x": whirl(0.95, 5, 2),
    "halberd_1": stab(0.55, 6), "halberd_2": right_to_left(0.6, 6), "halberd_3": overhead(0.7, 6), "halberd_x": stab(0.75, 6, 1.6),
    "battlestaff_1": right_to_left(0.42, 5), "battlestaff_2": left_to_right(0.42, 5), "battlestaff_3": stab(0.45, 6), "battlestaff_x": twirl(1.0),
    "doubleaxe_1": right_to_left(0.65, 4), "doubleaxe_2": left_to_right(0.65, 4), "doubleaxe_3": overhead(0.75, 4, 1.2), "doubleaxe_x": whirl(0.95, 4, 2, 6),
    "greathammer_1": right_to_left(0.8, 4), "greathammer_2": rising(0.8, 4), "greathammer_3": overhead(0.9, 4, 1.3), "greathammer_x": slam(1.0, 4),
    "flail_1": lash(0.55), "flail_2": lash(0.55, True), "flail_3": overhead(0.65), "flail_x": whirl(0.9, rounds=2),
    "claws_1": stab(0.3, far=0.8), "claws_2": off_hand(0.3), "claws_3": rising(0.36), "claws_x": flurry(0.7, 4),
    "scythe_1": right_to_left(0.65, 6, 10), "scythe_2": left_to_right(0.65, 6, 10), "scythe_3": whirl(0.75, 6), "scythe_x": whirl(0.95, 6, 2, 8),
    "whip_1": lash(0.5), "whip_2": lash(0.5, True), "whip_3": overhead(0.55), "whip_x": lash(0.7),
    "roll": roll(0.5, 0), "roll_right": roll(0.5, 90), "roll_left": roll(0.5, -90), "roll_back": roll(0.5, 180),
    "stance_shoulder": stance(arm=(12, -32), blade=(178, 58), left=None),
    "stance_spear": stance(arm=(28, -12), blade=(20, 60), grip=7),
    "stance_pole": stance(arm=(35, -55), blade=(-40, 38), grip=8),
}


def compact(v, deep=0):
    if isinstance(v, dict) and deep < 5:
        pad = " " * deep
        return "{\n" + ",\n".join(f"{pad} {json.dumps(k)}: {compact(x, deep + 1)}" for k, x in v.items()) + f"\n{pad}}}"
    return json.dumps(v, separators=(",", ":"))


# (One file has room for 64.)
ticks = []
for file, some in (("moves", {k: v for k, v in MOVES.items() if "_" in k and k[-2:] in ("_1", "_2", "_3", "_x")}), ("body", {k: v for k, v in MOVES.items() if k[-2:] not in ("_1", "_2", "_3", "_x")})):
    text = compact({"format_version": "1.8.0", "animations": {f"animation.armsmaster.{k}": v for k, v in some.items()}})
    (OUT / f"{file}.animation.json").write_text(text + "\n")
    ticks += [(k, round(v["animation_length"] * 20)) for k, v in some.items()]
    print(file, len(some), "moves,", len(text) // 1024, "KiB")
rows = "\n".join(f'    ("{k}", {n}),' for k, n in sorted(ticks))
(OUT.parent / "src/moves.rs").write_text(f"//! How many ticks each animation takes. Written by `tools/armsmaster/gen_moves.py`.\n\npub static TICKS: &[(&str, u64)] = &[\n{rows}\n];\n")
