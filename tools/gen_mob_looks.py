#!/usr/bin/env python3
"""Draws every picture of the Unique Mobs plugin: faces, clothes and the mini-bosses' gear.

    python3 tools/gen_mob_looks.py            writes plugins/uniquemobs/assets/**.png

Each picture is a worn picture laid out as the game's armour pictures are (64x32). A box of
the body is painted as a strip that runs round it: its right side, its front, its left side
and its back. Skin is written with alpha 254 instead of 255: the plugin finds it by that and
gives it the colour of the mob (green zombies, tan husks, teal drowned). The plugin also
makes the item icons and the baby shapes from these pictures. All of it is original art.
"""

import os
import random
import sys

from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "plugins", "uniquemobs", "assets")

# box: (u, v, width, height, depth) in the armour layout
HEAD, HAT, BODY, ARM, LEG = (0, 0, 8, 8, 8), (32, 0, 8, 8, 8), (16, 16, 8, 12, 4), (40, 16, 4, 12, 4), (0, 16, 4, 12, 4)

SKIN = (92, 138, 66)
BONE = (198, 198, 190)


def shade(c, f):
    return tuple(max(0, min(255, round(v * f))) for v in c[:3])


def hexc(s):
    return tuple(int(s[i : i + 2], 16) for i in (0, 2, 4))


class Box:
    """One box of the body on a picture: paint on its strip (x goes round) or its ends."""

    def __init__(self, pic, box):
        self.pic, (self.u, self.v, self.w, self.h, self.d) = pic, box
        self.front, self.left, self.back, self.round = self.d, self.d + self.w, 2 * self.d + self.w, 2 * (self.w + self.d)

    def px(self, x, y, c, skin=False, grain=0.05):
        if c is None or not 0 <= y < self.h:
            return
        self.pic.put(self.u + x % self.round, self.v + self.d + y, c, skin, grain)

    def rect(self, x, y, w, h, c, **k):
        for j in range(h):
            for i in range(w):
                self.px(x + i, y + j, c, **k)

    def ring(self, y, h, c, **k):
        self.rect(0, y, self.round, h, c, **k)

    def end(self, c, bottom=False, x=0, y=0, w=None, h=None, **k):
        for j in range(h or self.d):
            for i in range(w or self.w):
                self.pic.put(self.u + self.d + (self.w if bottom else 0) + x + i, self.v + y + j, c, k.get("skin", False), k.get("grain", 0.05))

    def all(self, c, **k):
        self.ring(0, self.h, c, **k)
        self.end(c, **k)
        self.end(c, bottom=True, **k)

    def art(self, x, y, rows, colours):
        for j, row in enumerate(rows):
            for i, ch in enumerate(row):
                if ch in colours:
                    c = colours[ch]
                    self.px(x + i, y + j, c[0] if isinstance(c, list) else c, skin=isinstance(c, list), grain=0.03)


class Pic:
    def __init__(self, seed):
        self.im = Image.new("RGBA", (64, 32))
        self.p, self.rng = self.im.load(), random.Random(seed)
        self.head, self.hat, self.body, self.arm, self.leg = (Box(self, b) for b in (HEAD, HAT, BODY, ARM, LEG))

    def put(self, x, y, c, skin=False, grain=0.05):
        self.p[x, y] = shade(c, 1 + self.rng.uniform(-grain, grain)) + (254 if skin else 255,)

    def save(self, *path):
        self.im.save(os.path.join(OUT, *path[:-1], path[-1] + ".png"))


# ---------- heads ----------

BLACK, WHITE = (24, 22, 26), (232, 232, 226)


def head(name, rows, *, hair=None, sides=3, back=5, top=True, bone=False, folder="faces", extra=None, **more):
    """A head: `rows` is its front, eight rows of eight. Letters: S skin, s and d darker
    skin, l lighter; H hair, h darker hair; the rest from `more`. Hair goes `sides` rows
    down the sides and `back` rows down the back."""
    pic = Pic(name)
    base = BONE if bone else SKIN
    b = pic.head
    b.all(base, skin=True)
    b.ring(6, 2, shade(base, 0.9), skin=True)
    b.end(shade(base, 0.72), bottom=True, skin=True)
    for x in (3, b.left + 4):  # ears
        b.rect(x, 3, 1, 2, shade(base, 0.8), skin=True)
    if bone:
        for x in (2, b.left + 3):
            b.rect(x, 5, 3, 1, shade(base, 0.7), skin=True)
    colours = {"S": [base], "s": [shade(base, 0.82)], "d": [shade(base, 0.6)], "l": [shade(base, 1.16)], "B": BLACK, "W": WHITE}
    if hair:
        dark = shade(hair, 0.76)
        colours |= {"H": hair, "h": dark}
        if top:
            b.end(hair, grain=0.1)
        for x in range(8):
            # Ragged ends, a little lower towards the back of the head.
            n = sides + (1 if x < 3 else 0) + pic.rng.choice((0, 0, 1))
            for y in range(n):
                c = dark if y == n - 1 or pic.rng.random() < 0.25 else hair
                b.px(x, y, c, grain=0.08)
                b.px(b.left + 7 - x, y, c, grain=0.08)
            m = back + pic.rng.choice((-1, 0, 0, 1))
            for y in range(m):
                b.px(b.back + x, y, dark if y >= m - 1 or pic.rng.random() < 0.25 else hair, grain=0.08)
    colours |= more
    b.art(b.front, 0, rows, colours)
    if extra:
        extra(pic)
    pic.save(folder, name)


def cap(colour, brim, height=3, badge=None, tall=0):
    """A hat: a band round the head, on the outer layer too so that it stands out."""

    def paint(pic):
        for b in (pic.head, pic.hat):
            b.end(shade(colour, 1.05))
            b.ring(0, height, colour)
            b.ring(height - 1, 1, shade(colour, 0.75))
            if tall:
                b.ring(0, tall, shade(colour, 1.1))
        for x in range(-1, 9):
            pic.hat.px(pic.hat.front + x, height, brim)
        pic.head.rect(pic.head.front, height, 8, 1, brim)
        if badge:
            for b in (pic.head, pic.hat):
                b.rect(b.front + 3, 0 + (height > 2), 2, 1, badge)

    return paint


def brimmed(colour, band, height=3):
    def paint(pic):
        for b in (pic.head, pic.hat):
            b.end(colour, grain=0.12)
            b.ring(0, height, colour, grain=0.12)
            b.ring(height - 1, 1, band)
        pic.hat.ring(height, 1, shade(colour, 0.85), grain=0.12)
        pic.head.ring(height, 1, shade(colour, 0.7), grain=0.12)

    return paint


def beard(colour, length=3):
    def paint(pic):
        for b in (pic.head, pic.hat):
            b.rect(b.front, 8 - length, 1, length, colour, grain=0.1)
            b.rect(b.front + 7, 8 - length, 1, length, colour, grain=0.1)
            b.rect(b.front, 7, 8, 1, shade(colour, 0.85), grain=0.1)
            b.rect(b.front - 2, 8 - length, 2, length - 1, colour, grain=0.1)
            b.rect(b.left, 8 - length, 2, length - 1, colour, grain=0.1)

    return paint


def specs(frame, glass, eyes=True):
    """Two lenses with a rim above them, a bridge over the nose and arms to the ears."""

    def paint(pic):
        for b in (pic.head, pic.hat):
            for x in (0, 5):
                b.rect(b.front + x, 3, 3, 1, frame, grain=0)
                b.rect(b.front + x, 4, 3, 1, glass, grain=0)
                if eyes:
                    b.px(b.front + x + 1, 4, BLACK, grain=0)
            b.rect(b.front + 3, 4, 2, 1, frame, grain=0)
            b.rect(b.front - 5, 4, 5, 1, frame, grain=0)
            b.rect(b.left, 4, 5, 1, frame, grain=0)

    return paint


def mohawk(colour):
    """A strip of hair over a shaved head."""

    def paint(pic):
        for x in (0, pic.head.left, pic.head.back):
            for y in range(4 if x == pic.head.back else 3):
                for i in range(8):
                    if (i + y) % 2 == 0:
                        pic.head.px(x + i, y, shade(SKIN, 0.78), skin=True)
        for b in (pic.head, pic.hat):
            b.end(colour, x=3, w=2, grain=0.15)
            b.rect(b.back + 3, 0, 2, 6, colour, grain=0.15)
            b.rect(b.front + 3, 0, 2, 2, colour, grain=0.15)

    return paint


def bandana(colour, dots, rows=2):
    def paint(pic):
        b = pic.head
        b.end(colour)
        b.ring(0, rows, colour)
        for x in range(0, 32, 3):
            b.px(x, x % 2, dots)
        pic.hat.rect(pic.hat.back + 3, rows - 1, 2, 4, shade(colour, 0.85))

    return paint


def both(*paints):
    return lambda pic: [p(pic) for p in paints]


def faces():
    brown, blond, ginger, grey, dark = hexc("5b3a22"), hexc("c9a24e"), hexc("b3541e"), hexc("9a9a96"), hexc("2b2420")
    head("shaggy", ["HHHHHHHH", "HHhHHHhH", "HhSSShSH", "HSSSSSSh", "SWBSSBWS", "SSSssSSS", "SSddddSS", "SSSssSSS"], hair=brown, sides=4, back=7)
    head("scarred", ["SSSSSSSS", "SSSSSdSS", "SSSSdRdS", "SddSSdSS", "SBBSSrBS", "SSSssdSS", "SdBdBdBS", "SSSSSSSS"], R=hexc("8c2f2a"), r=hexc("c23b30"))
    head("punk", ["SSSCCSSS", "SSSSSSSS", "SSSSSSSS", "SddSSddS", "SRBSSBRS", "SSSssSSS", "SSBBBBGS", "SSSSSSSS"], C=hexc("a834c4"), R=hexc("d8d040"), G=hexc("d8d8d8"), extra=mohawk(hexc("a834c4")))
    head("bookworm", ["HHHHHHHH", "HHHHHHHH", "HhSSSShH", "SSSSSSSS", "SBSSSSBS", "SSSssSSS", "SSSddWSS", "SSSSSSSS"], hair=dark, sides=3, back=5, extra=specs(hexc("1b1b1f"), hexc("bfe3ee")))
    head("grandpa", ["SSSSSSSS", "SSsSSsSS", "SSSSSSSS", "HHHSSHHH", "SWBSSBWS", "SSSssSSS", "SHHHHHHS", "HHHddHHH"], hair=grey, sides=4, back=4, top=False, extra=beard(shade(grey, 1.15), 2))
    head("grandma", ["HHHHHHHH", "HhHHHHhH", "HSSSSSSH", "HSSSSSSH", "SBWSSWBS", "SSSssSSS", "SSSRRSSS", "SSSSSSSS"], hair=shade(grey, 1.2), sides=5, back=6, R=hexc("b8323c"),
         extra=both(specs(hexc("c8a44c"), hexc("d8ecec")), lambda p: p.hat.rect(p.hat.back + 2, 1, 4, 4, shade(grey, 1.1), grain=0.1)))
    head("blonde", ["HHHHHHHH", "HHHHHHHH", "HHSSSSHH", "HSSSSSSH", "HBWSSWBH", "HSSssSSH", "HSSRRSSH", "HSSSSSSH"], hair=blond, sides=8, back=8, R=hexc("a03848"))
    head("trucker", ["SSSSSSSS"] * 3 + ["SSSSSSSS", "SWBSSBWS", "SSSssSSS", "ShhhhhhS", "SSdBBdSS"], hair=brown, sides=5, back=5, extra=cap(hexc("b3282d"), hexc("8a1c22"), badge=WHITE))
    head("farmhand", ["SSSSSSSS"] * 4 + ["SBWSSWBS", "SSSssSSS", "SSBBBdYY", "SSSSSSSS"], hair=ginger, sides=5, back=6, Y=hexc("d9bd55"), extra=brimmed(hexc("d9bb5e"), hexc("9c4030")))
    head("cook", ["SSSSSSSS"] * 3 + ["SSSSSSSS", "SBWSSWBS", "SHHssHHS", "HSHHHHSH", "SSSddSSS"], hair=dark, sides=4, back=4, extra=cap(hexc("f0f0ec"), hexc("cfcfca"), tall=2))
    head("officer", ["SSSSSSSS"] * 3 + ["SSSSSSSS", "SWBSSBWS", "SSSssSSS", "SSddddSS", "SSSSSSSS"], hair=dark, sides=4, back=5, extra=cap(hexc("26345e"), hexc("121522"), badge=hexc("f0cc4a")))
    head("builder", ["SSSSSSSS"] * 3 + ["SSSSSSSS", "SBWSSWBS", "SSSssSSS", "SsBBBBsS", "SsssssSS"], hair=brown, sides=4, back=4, extra=cap(hexc("f2b71f"), hexc("d99a10")))
    head("beanie", ["SSSSSSSS"] * 3 + ["HhSSSShH", "SBWSSWBS", "SSSssSSS", "SSSBBSSS", "SSSSSSSS"], hair=brown, sides=5, back=6, extra=brimmed(hexc("37776f"), hexc("d8d2be"), 2))
    head("bandaged", ["WWWWWWWW", "WwWWWwWW", "SSSwWWWW", "SSSSSWWw", "SWBSSwWW", "SSSssSRW", "SSdBBdSS", "SSSSSSSS"], W=hexc("ddd6c2"), w=hexc("b9b09a"), R=hexc("93322c"),
         extra=lambda p: (p.head.end(hexc("ddd6c2")), p.head.rect(p.head.left, 0, 8, 4, hexc("d3cbb5")), p.head.rect(p.head.back, 0, 8, 3, hexc("d3cbb5")), p.head.rect(0, 0, 8, 2, hexc("d3cbb5"))))
    head("ginger", ["HHHHHHHH", "HHhHHhHH", "SSSSSSSS", "HHSSSSHH", "SWBSSBWS", "SSSssSSS", "HHHHHHHH", "HHhddhHH"], hair=ginger, sides=5, back=5, extra=beard(ginger, 3))
    head("pirate", ["SSSSSSSS", "SSSSSSSS", "BSSSSSSS", "SBBSSssS", "BBBBSWBS", "SBSssSSS", "SSBGBBSS", "SShhhhSS"], hair=dark, sides=3, back=4, G=hexc("eac04a"), extra=bandana(hexc("a3262a"), WHITE))
    head("clown", ["WWWWWWWW", "WWWWWWWW", "WcWWWWcW", "WcWWWWcW", "WBWWWWBW", "WWWRRWWW", "WRWWWWRW", "WWRRRRWW"], hair=hexc("d8452c"), sides=6, back=6, top=False, W=hexc("ece8e0"), c=hexc("3c6cc8"), R=hexc("d2262c"),
         extra=lambda p: (p.hat.rect(p.hat.front + 3, 5, 2, 1, hexc("e2302f"), grain=0), p.hat.rect(5, 1, 3, 4, hexc("d8452c"), grain=0.12), p.hat.rect(p.hat.left, 1, 3, 4, hexc("d8452c"), grain=0.12)))
    head("brains", ["PpPpPPpP", "dPPpPpPd", "SddddddS", "SSSSSSSS", "SWBSSBWS", "SSSssSSS", "SdBBBBdS", "SSSrSSSS"], P=hexc("d58b94"), p=hexc("a85a68"), r=hexc("8f2b28"),
         extra=lambda p: (p.head.end(hexc("cf828c"), grain=0.2), [p.head.rect(x, 0, 8, 1, hexc("c87a86"), grain=0.2) for x in (0, p.head.left, p.head.back)]))
    head("cool", ["HHHHHHHH", "HHHHhHHH", "HSSSSSHH", "SSSSSSSS", "SSSSSSSS", "SSSssSSS", "SSSSBBSS", "SSSSSSSS"], hair=dark, sides=3, back=5, extra=specs(hexc("101014"), hexc("2a2c3c"), eyes=False))
    head("jogger", ["HHHHHHHH", "RRRRRRRR", "RRRRRRRR", "SSSSSSSS", "SWBSSBWS", "SSSssSSS", "SSBBBBSS", "SSSSSSSS"], hair=brown, sides=5, back=6, R=hexc("e05a7a"),
         extra=lambda p: [b.ring(1, 2, hexc("e05a7a")) or b.ring(2, 1, WHITE) for b in (p.head, p.hat)])


def skulls():
    k = dict(bone=True, folder="skulls")
    eye = ["SBBSSBBS", "SBBSSBBS", "SSSddSSS", "dBdBdBdB"]
    plain = lambda top: top + eye
    head("cracked", ["SSSdSSSS", "SSSdSSSS", "SSdSdSSS", "SSSSSdSS", "SBBSSBBS", "SBBSSBBS", "SSSddSSS", "dBdBdBdB"], **k)
    head("mossy", ["mSSSmmSS", "mmSSSmSS", "SmSSSSSm", "SSSSSSSm", "SBBSSBBS", "mBBSSBBS", "mSSddSSS", "dBdBdBdB"], m=hexc("5d7f34"),
         extra=lambda p: [p.head.px(p.rng.randrange(32), p.rng.randrange(6), hexc(p.rng.choice(["5d7f34", "49682a"]))) for _ in range(46)] + [p.head.end(hexc("5d7f34"), x=p.rng.randrange(6), y=p.rng.randrange(6), w=2, h=2, grain=0.15) for _ in range(6)], **k)
    head("corsair", ["SSSSSSSS", "SSSSSSSS", "BBSSSSSS", "SSBBSSSS", "SBBSBBBS", "SBBSBBBS", "SSSddBSS", "dBdYdBdB"], Y=hexc("e9bb3e"), extra=bandana(hexc("2f3f78"), hexc("d8d8d0")), **k)
    head("gentleman", plain(["SSSSSSSS"] * 3 + ["SSSSSSSS"]), extra=brimmed(hexc("26232b"), hexc("8a2433"), 3), **k)
    head("miner", plain(["SSSSSSSS"] * 4), extra=cap(hexc("7c7f86"), hexc("5a5c62"), badge=hexc("ffe88a")), **k)
    head("ember", ["SSSSSSSS", "SSSdSSSS", "SSSSSSSS", "SSSSSSSS", "SOoSSoOS", "SoOSSOoS", "SSSddSSS", "dodOdodO"], O=hexc("ff9a2e"), o=hexc("d9541c"),
         extra=lambda p: [p.head.px(x, 7, hexc("3a3330")) for x in range(32) if x not in range(8, 16)], **k)
    head("flowered", ["RSSYSSRS", "gRgSgYgS", "SSSSSSSS", "SSSSSSSS", "SBBSSBBS", "SBBSSBBS", "SSSddSSS", "dBdBdBdB"], R=hexc("d4424e"), Y=hexc("efc63f"), g=hexc("4c7a35"),
         extra=lambda p: [p.head.px(x, 1, hexc("4c7a35")) or (p.head.px(x, 0, hexc(["d4424e", "efc63f", "e8e6f0"][x // 2 % 3])) if x % 2 == 0 else None) for x in list(range(0, 8)) + list(range(16, 32))], **k)
    head("painted", ["SSSRRSSS", "SSRSSRSS", "SSSSSSSS", "RSSSSSSR", "RBBSSBBR", "SBBSSBBS", "SRSddSRS", "dBdBdBdB"], R=hexc("b23b2a"), **k)


# ---------- clothes ----------


def torso(pic, body, sleeve=None, length=12, sleeve_length=10, cuff=None):
    pic.body.all(body)
    pic.body.ring(11, 1, shade(body, 0.8))
    if length < 12:
        for y in range(length, 12):
            for x in range(24):
                pic.im.putpixel((16 + x, 20 + y), (0, 0, 0, 0))
    if sleeve and sleeve_length:
        pic.arm.end(sleeve)
        pic.arm.ring(0, sleeve_length, sleeve)
        pic.arm.ring(sleeve_length - 1, 1, cuff or shade(sleeve, 0.78))


def tears(pic, box, n):
    """Holes, for clothes that have been underground for a while."""
    for _ in range(n):
        x, y = pic.rng.randrange(box.round), pic.rng.randrange(2, box.h)
        pic.p[box.u + x, box.v + box.d + y] = (0, 0, 0, 0)


def shirt(name, body, *, sleeve=None, sleeves=10, cuff=None, holes=2, paint=None):
    pic = Pic("shirt " + name)
    torso(pic, body, sleeve or body, sleeve_length=sleeves, cuff=cuff)
    if paint:
        paint(pic, pic.body, pic.arm)
    tears(pic, pic.body, holes)
    tears(pic, pic.arm, holes)
    pic.save("shirts", name)


def checks(a, b, dark, sleeves):
    def paint(pic, body, arm):
        for box, h in ((body, 12), (arm, sleeves)):
            for x in range(box.round):
                for y in range(h):
                    m, n = x % 4 < 2, y % 4 < 2
                    box.px(x, y, dark if m and n else b if m or n else a)

    return paint


def shirts():
    f = BODY[4]  # the first column of the front
    red, navy, khaki, white = hexc("b5322e"), hexc("2c3a63"), hexc("9c8a5a"), hexc("dcdcd4")
    shirt("flannel", red, paint=checks(red, shade(red, 0.7), hexc("2a1c1c"), 10))
    shirt("lumberjack", hexc("3f7a45"), paint=checks(hexc("3f7a45"), hexc("2c5733"), hexc("18241a"), 10))

    def hoodie(p, b, a):
        b.rect(f + 2, 7, 4, 3, shade(hexc("6b6f7a"), 0.8))
        b.rect(f + 3, 0, 1, 4, white), b.rect(f + 5, 0, 1, 3, white)
        b.rect(16, 0, 8, 3, shade(hexc("6b6f7a"), 0.85))

    shirt("hoodie", hexc("6b6f7a"), paint=hoodie)
    shirt("band_shirt", hexc("1f1d24"), sleeves=5, paint=lambda p, b, a: b.art(f + 1, 2, ["RRRRRR", ".WBWB.", ".WWWW.", "..WW.."], {"R": hexc("c33a2c"), "W": white, "B": BLACK}))
    shirt("striped", white, sleeves=6, paint=lambda p, b, a: [box.ring(y, 1, hexc("2f5fa8")) for box, h in ((b, 12), (a, 6)) for y in range(1, h, 3)])

    def suit(p, b, a):
        b.art(f, 0, ["ccWRWcc.", ".cWRWc..", "..cRc...", "...R....", "...w...."], {"W": white, "R": hexc("a5262f"), "c": hexc("34343e"), "w": hexc("c9b45c")})
        b.rect(f + 6, 3, 1, 1, white), b.rect(f + 4, 5, 1, 6, hexc("1a1a20")), b.px(f + 3, 7, hexc("c9b45c"))
        a.ring(9, 1, white)

    shirt("suit", hexc("25252d"), paint=suit, holes=1)

    def coat(p, b, a):
        b.art(f, 0, ["wwSBSww.", ".wwBww.."], {"S": hexc("7fa8c4"), "B": hexc("394a66"), "w": hexc("c4c4c0")})
        b.rect(f + 4, 2, 1, 10, hexc("bcbcb8")), b.rect(f + 5, 4, 2, 1, hexc("bcbcb8")), b.px(f + 6, 3, hexc("3358c0"))
        for x, y in ((f + 1, 7), (f + 2, 8), (f + 2, 9)):
            b.px(x, y, hexc("69a03a"))

    shirt("lab_coat", hexc("e4e4de"), paint=coat, holes=1)

    def vest(p, b, a):
        for box in (b,):
            box.ring(4, 1, hexc("e8e8d8"), grain=0), box.ring(8, 1, hexc("e8e8d8"), grain=0)
        for x in (f + 1, f + 6, 17, 22):
            b.rect(x, 0, 1, 12, hexc("e8e8d8"), grain=0)
        b.rect(f + 3, 0, 2, 3, navy)

    shirt("work_vest", hexc("f07a1c"), sleeve=navy, paint=vest, holes=0)
    shirt("sweater", hexc("7a2f46"), paint=lambda p, b, a: [box.px(x, y, hexc("e6c776")) for box, h in ((b, 12), (a, 10)) for x in range(box.round) for y in (4, 5) if (x + y) % 2 == 0] + [b.ring(0, 1, hexc("5e2436")), a.ring(8, 2, hexc("5e2436"))])
    shirt("cardigan", hexc("a78fb8"), paint=lambda p, b, a: (b.rect(f + 3, 0, 2, 12, hexc("ece4da")), [b.px(f + 5, y, hexc("5c4a68")) for y in (2, 5, 8)], b.ring(10, 2, hexc("8a749c"))))

    def uniform(p, b, a):
        b.rect(f + 3, 0, 2, 7, hexc("15182a")), b.art(f + 1, 3, ["Y"], {"Y": hexc("f0cc4a")})
        b.ring(10, 2, hexc("15151a")), b.rect(f + 3, 10, 2, 2, hexc("c8b050")), a.rect(8, 2, 3, 2, hexc("f0cc4a"))

    shirt("uniform", hexc("37508c"), paint=uniform, holes=1)

    def apron(p, b, a):
        b.rect(f + 1, 2, 6, 10, hexc("efeee8")), b.rect(f + 2, 0, 1, 2, white), b.rect(f + 5, 0, 1, 2, white)
        for x, y in ((3, 6), (4, 6), (4, 7), (2, 9), (6, 4)):
            b.px(f + x, y, hexc("a8392e"))

    shirt("apron", hexc("7f98ad"), sleeves=6, paint=apron, holes=1)

    def varsity(p, b, a):
        b.rect(f + 3, 0, 2, 12, hexc("e9e2cf")), b.ring(11, 1, hexc("e9e2cf"))
        b.art(f + 5, 3, ["YY", "Y.", "YY"], {"Y": hexc("f0c84a")}), a.ring(8, 1, hexc("234a8a"))

    shirt("varsity", hexc("234a8a"), sleeve=hexc("e9e2cf"), paint=varsity)

    def tropical(p, b, a):
        for box, h in ((b, 12), (a, 5)):
            for _ in range(box.round * h // 9):
                x, y, c = p.rng.randrange(box.round), p.rng.randrange(h), hexc(p.rng.choice(["f4a83a", "f06a8a", "f2ead0", "3c9a52"]))
                box.px(x, y, c), box.px(x + 1, y, c) if p.rng.random() < 0.6 else None

    shirt("tropical", hexc("1f97a8"), sleeves=5, paint=tropical)
    shirt("prisoner", hexc("e2ddd0"), paint=lambda p, b, a: [box.ring(y, 1, hexc("26262a")) for box, h in ((b, 12), (a, 10)) for y in range(0, h, 3)] + [b.rect(f + 1, 4, 3, 1, hexc("c0562c"))], holes=1)
    shirt("rags", khaki, sleeves=7, holes=14, paint=lambda p, b, a: [b.px(p.rng.randrange(24), p.rng.randrange(12), hexc("6f5f3a")) for _ in range(40)])
    shirt("football", hexc("1e8a4c"), sleeves=5, holes=1, paint=lambda p, b, a: (b.art(f + 2, 3, ["WW.WWW", ".W.W.W", ".W.WWW", ".W.W.W", ".W.WWW"], {"W": white}), b.art(17, 3, ["WW.WWW", ".W.W.W", ".W.WWW", ".W.W.W", ".W.WWW"], {"W": white}), a.ring(4, 1, white)))
    shirt("gown", hexc("d9a6c4"), sleeves=4, holes=3, paint=lambda p, b, a: (b.ring(6, 1, hexc("a0507e")), b.rect(f + 2, 0, 4, 1, hexc("f4e8ee")), b.px(f + 3, 6, hexc("f0d070"))))


def trousers():
    def pair(name, colour, *, length=11, hem=None, belt=None, holes=1, paint=None):
        pic = Pic("trousers " + name)
        pic.body.ring(7, 5, colour)
        pic.body.end(colour, bottom=True)
        pic.leg.end(colour)
        pic.leg.ring(0, length, colour)
        pic.leg.ring(length - 1, 1, hem or shade(colour, 0.75))
        pic.body.ring(8, 1, belt or shade(colour, 0.7))
        if belt:
            pic.body.rect(BODY[4] + 3, 8, 2, 1, hexc("d8c060"))
        if paint:
            paint(pic, pic.body, pic.leg)
        tears(pic, pic.leg, holes)
        pic.save("trousers", name)

    pair("jeans", hexc("3a5686"), hem=hexc("8ea6c8"), belt=hexc("4a3220"), paint=lambda p, b, l: l.rect(5, 4, 2, 2, hexc("6f8cb8")))
    pair("ripped_jeans", hexc("5b79a6"), holes=7, belt=hexc("222226"))
    pair("slacks", hexc("2b2b33"), belt=hexc("151518"), paint=lambda p, b, l: l.rect(6, 0, 1, 11, hexc("393943")))
    pair("khakis", hexc("a8956a"), belt=hexc("5c4028"))
    pair("cargo", hexc("5c6440"), paint=lambda p, b, l: (l.rect(1, 4, 2, 3, hexc("4a5133")), l.rect(9, 4, 2, 3, hexc("4a5133"))))
    pair("capris", hexc("c8bfa4"), length=8, hem=hexc("e8e0c8"))
    pair("track_bottoms", hexc("26262c"), holes=0, paint=lambda p, b, l: (l.rect(1, 0, 1, 11, WHITE), l.rect(3, 0, 1, 11, WHITE), l.rect(9, 0, 1, 11, WHITE), l.rect(11, 0, 1, 11, WHITE)))
    pair("prison_bottoms", hexc("e2ddd0"), paint=lambda p, b, l: [l.ring(y, 1, hexc("26262a")) for y in range(1, 11, 3)])
    pair("skirt", hexc("7c3550"), length=7, holes=0, hem=hexc("c98a4a"), paint=lambda p, b, l: [l.rect(x, 0, 1, 6, hexc("63283f")) for x in range(0, 16, 3)])
    pair("patched", hexc("7a6248"), holes=3, paint=lambda p, b, l: (l.rect(5, 5, 2, 2, hexc("9c3e34")), l.rect(9, 2, 2, 2, hexc("456a7a"))))


def shoes():
    def pair(name, colour, sole, *, height=3, paint=None):
        pic = Pic("shoes " + name)
        pic.leg.ring(12 - height, height, colour)
        pic.leg.ring(11, 1, sole)
        pic.leg.end(sole, bottom=True)
        if paint:
            paint(pic, pic.leg)
        pic.save("shoes", name)

    pair("sneakers", hexc("c6323a"), WHITE, paint=lambda p, l: l.rect(5, 9, 2, 1, WHITE))
    pair("white_trainers", hexc("e4e4e0"), hexc("9aa0a8"), paint=lambda p, l: l.rect(0, 10, 4, 1, hexc("2f6fc0")) or l.rect(8, 10, 4, 1, hexc("2f6fc0")))
    pair("work_boots", hexc("8a5a2c"), hexc("33241a"), height=5, paint=lambda p, l: [l.rect(5, y, 2, 1, hexc("d8b060")) for y in (8, 10)])
    pair("dress_shoes", hexc("1c1a1e"), hexc("0e0d10"), height=2)
    pair("wellingtons", hexc("2f6a3a"), hexc("1c3a22"), height=6, paint=lambda p, l: l.ring(6, 1, hexc("e0d8b8")))
    pair("slippers", hexc("d98aa8"), hexc("a85a78"), height=2, paint=lambda p, l: l.rect(5, 10, 2, 1, WHITE))
    pair("one_sock", hexc("d8d8d0"), hexc("a8a8a0"), height=4, paint=lambda p, l: l.ring(8, 1, hexc("4a78b8")))


# ---------- the mini-bosses' gear ----------


def gear(boss, base, trim, helmet, chest, legs, boots):
    """Four pictures: each painter gets the picture and its box(es)."""
    for part, paint in (("helmet", helmet), ("chestplate", chest), ("leggings", legs), ("boots", boots)):
        pic = Pic(f"{boss} {part}")
        if part == "helmet":
            pic.head.all(base)
            pic.head.ring(7, 1, shade(base, 0.7))
        elif part == "chestplate":
            pic.body.all(base), pic.arm.end(base), pic.arm.ring(0, 12, base)
            pic.body.ring(11, 1, shade(base, 0.7)), pic.arm.ring(0, 3, trim), pic.arm.end(trim), pic.arm.ring(3, 1, shade(trim, 0.65)), pic.arm.ring(10, 2, shade(base, 0.7))
        elif part == "leggings":
            pic.body.ring(7, 5, base), pic.leg.end(base), pic.leg.ring(0, 12, base), pic.body.ring(8, 1, trim)
        else:
            pic.leg.ring(6, 6, base), pic.leg.ring(6, 1, trim), pic.leg.ring(11, 1, shade(base, 0.55)), pic.leg.end(shade(base, 0.5), bottom=True)
        if paint:
            paint(pic)
        pic.save("bosses", f"{boss}_{part}")


def front(rows, colours, layer="head"):
    def paint(pic):
        b = getattr(pic, layer)
        b.art(b.front, 0, rows, colours)

    return paint


def bosses():
    f, X = BODY[4], hexc
    red_eye, blood = X("ff4a3a"), X("8f1f1e")

    # The Butcher: a stitched leather mask, a filthy apron, chains.
    hide, stitch = X("a8845c"), X("3b2a1c")
    gear("butcher", X("5a3a2c"), X("77777f"),
         lambda p: (p.head.all(hide), front(["HHHHHHHH", "HHHtHHHH", "HtHHHHtH", "HBBHHBBH", "HBRHHRBH", "HHHtHHHH", "tBtBtBtB", "HHHHbbHH"], {"H": hide, "t": stitch, "B": BLACK, "R": red_eye, "b": blood})(p), p.head.rect(p.head.back + 3, 0, 2, 8, stitch), p.head.end(stitch, x=3, w=1)),
         lambda p: (p.body.rect(f + 1, 1, 6, 11, X("cfc6b4")), [p.body.px(f + 1 + p.rng.randrange(6), 2 + p.rng.randrange(10), blood) for _ in range(26)], p.body.rect(f + 1, 0, 1, 1, stitch), p.body.rect(f + 6, 0, 1, 1, stitch), [p.body.px(16 + i, 2 + i, X("9a9aa2")) for i in range(8)]),
         lambda p: (p.leg.rect(4, 0, 4, 7, X("bdb39f")), [p.leg.px(4 + p.rng.randrange(4), p.rng.randrange(7), blood) for _ in range(9)]),
         lambda p: p.leg.ring(9, 1, X("77777f")))

    # The Plague Doctor: a beaked mask under a black hat, a waxed coat.
    coat, beak = X("23212b"), X("b9a27a")

    def doctor(p):
        for b in (p.head, p.hat):
            b.end(X("17161c")), b.ring(0, 2, X("17161c")), b.ring(1, 1, X("5c2a78"))
        p.hat.ring(2, 1, X("17161c"))
        front(["........", "........", "BBBBBBBB", "bGGbbGGb", "bGgbbGgb", "bbbKKbbb", "bbKKKKbb", "BbKBBKbB"], {"B": coat, "b": beak, "K": X("8f7850"), "G": X("8fe05a"), "g": X("4f9a34")})(p)
        p.hat.art(p.hat.front + 2, 5, ["KKKK", "KBBK", ".KK."], {"K": X("a38a5e"), "B": X("4a3a24")})

    gear("plague_doctor", coat, X("35313f"), doctor,
         lambda p: (p.body.rect(f + 3, 0, 1, 12, X("0f0e13")), [p.body.px(f + 4, y, X("b0a060")) for y in (2, 5, 8)], p.body.ring(9, 1, X("5a4028")), p.body.rect(f, 9, 2, 3, X("6cc043")), p.body.rect(f + 6, 9, 1, 2, X("b84ac0")), p.arm.ring(9, 3, X("5a4028"))),
         lambda p: p.leg.rect(4, 0, 1, 12, X("35313f")), None)

    # The Gravedigger: a dented lantern helmet, a mud-caked coat with a rope.
    mud = X("4b4336")
    gear("gravedigger", X("3d4a45"), X("5f6f68"),
         lambda p: (front(["SSSSSSSS", "SSYYYYSS", "TTTTTTTT", "BBBBBBBB", "BEEBBEEB", "BBBBBBBB", "rrrrrrrr", "RRRRRRRR"], {"S": X("5f6f68"), "Y": X("ffd86a"), "T": X("2b332f"), "B": X("171a18"), "E": X("7de8c8"), "r": X("6b3a34"), "R": X("552c28")})(p), p.head.ring(6, 2, X("5e332d")), front(["SSSSSSSS", "SSYYYYSS", "TTTTTTTT"], {"S": X("5f6f68"), "Y": X("ffe89a"), "T": X("2b332f")}, "hat")(p)),
         lambda p: ([p.body.px(p.rng.randrange(24), 6 + p.rng.randrange(6), mud) for _ in range(40)], p.body.ring(8, 1, X("b89a5e")), [p.body.px(f + i, i, X("b89a5e")) for i in range(8)], p.body.rect(f + 6, 9, 1, 3, X("c9c9c0"))),
         lambda p: [p.leg.px(p.rng.randrange(16), 4 + p.rng.randrange(8), mud) for _ in range(40)],
         lambda p: p.leg.ring(9, 3, mud))

    # The Riot Guard: a visor, plates marked with a star.
    plate = X("2a3346")
    gear("riot_guard", plate, X("1b2130"),
         lambda p: (p.head.rect(p.head.front, 2, 8, 4, X("6fb4d8"), grain=0.03), p.head.art(p.head.front, 2, ["..W.....", ".W......", "W....W..", "....W..."], {"W": X("cdeaf6")}), p.head.ring(1, 1, X("e8c03c")), p.hat.rect(p.hat.front, 2, 8, 4, X("5b9fc4"), grain=0.03), p.hat.art(p.hat.front, 2, ["..W.....", ".W......", "W....W..", "....W..."], {"W": X("cdeaf6")}), p.head.rect(p.head.front + 1, 6, 6, 2, X("141821"))),
         lambda p: (p.body.rect(f, 1, 8, 5, X("3a4660")), p.body.rect(f, 7, 8, 1, X("e8c03c")), p.body.art(f + 5, 2, [".Y.", "YYY", ".Y."], {"Y": X("f2cf56")}), p.body.rect(17, 2, 6, 2, WHITE), p.body.ring(9, 1, X("111521")), p.arm.ring(5, 2, X("3a4660"))),
         lambda p: (p.leg.rect(4, 4, 4, 3, X("3a4660")), p.leg.rect(5, 4, 2, 1, X("5a6a8c"))), None)

    # The Sand Pharaoh: gold and blue, a striped headdress.
    gold, blue = X("e2b23a"), X("2458a6")

    def pharaoh(p):
        for b in (p.head, p.hat):
            b.end(gold)
            for x in range(8):
                b.end(blue, y=x, h=1) if x % 2 else None
            for x in (0, b.left, b.back):
                b.rect(x, 0, 8, 8, gold)
                [b.rect(x, y, 8, 1, blue) for y in range(1, 8, 2)]
        for x in range(2, 6):
            for y in range(8):
                p.p[p.hat.u + x, p.hat.v + 8 + y] = p.p[p.hat.u + 16 + x, p.hat.v + 8 + y]
        front(["GGGRRGGG", "bGGGGGGb", "GSSSSSSG", "bBBSSBBb", "GSESSESG", "bSSssSSb", "GSSdSSSG", "bSSGbSSb"], {"G": gold, "R": red_eye, "b": blue, "S": X("b89b68"), "s": X("8f7549"), "d": X("4a3a22"), "B": X("1c2a44"), "E": X("ffd24a")})(p)
        p.hat.rect(p.hat.front + 3, 0, 2, 1, red_eye, grain=0)

    gear("sand_pharaoh", X("d8ccae"), gold, pharaoh,
         lambda p: (p.body.ring(0, 1, gold), p.body.ring(1, 1, blue), p.body.ring(2, 1, gold), p.body.ring(3, 1, X("b8402e")), p.body.ring(8, 2, gold), p.body.rect(f + 3, 4, 2, 2, X("3fc0b0")), p.arm.ring(7, 2, gold)),
         lambda p: (p.body.ring(8, 2, gold), p.leg.rect(4, 0, 2, 9, blue), p.leg.ring(8, 1, gold)), lambda p: p.leg.ring(8, 1, blue))

    # The Drowned Admiral: a barnacled coat with gold braid, a sea-worn hat.
    sea, brass = X("1f3f5c"), X("c79a45")

    def admiral(p):
        for b in (p.head, p.hat):
            b.end(sea), b.ring(0, 3, sea), b.ring(2, 1, brass), b.rect(b.front + 3, 0, 2, 2, X("e8e0c8"))
        front(["........", "........", "........", "TTTTTTTT", "TCcTTCcT", "TTTttTTT", "wwwwwwww", "wWwwWwww"], {"T": X("5fa594"), "t": X("447c70"), "C": X("9ff6ff"), "c": X("38b8d8"), "w": X("3f6f58"), "W": X("5c9470")})(p)
        p.head.rect(4, 3, 4, 5, X("4f9080")), p.head.rect(p.head.left, 3, 4, 5, X("4f9080")), p.hat.rect(p.hat.front, 6, 8, 2, X("3f6f58"), grain=0.12)
        [p.head.px(p.rng.randrange(32), p.rng.randrange(3), X("d8c8b0")) for _ in range(7)]

    gear("drowned_admiral", sea, brass, admiral,
         lambda p: (p.body.rect(f + 3, 0, 2, 12, X("dcd4bc")), [(p.body.px(f + 2, y, brass), p.body.px(f + 5, y, brass)) for y in range(1, 11, 2)], p.body.ring(9, 1, X("4a3424")), [p.body.px(p.rng.randrange(24), p.rng.randrange(12), X("4f8a5c")) for _ in range(16)], p.arm.ring(8, 1, brass)),
         lambda p: (p.leg.all(X("cfc7ae")), [p.leg.px(p.rng.randrange(16), p.rng.randrange(12), X("4f8a5c")) for _ in range(14)]), None)

    # The Dread Ranger: a deep green hood, a quiver strap.
    cloth = X("2e4a2c")
    gear("dread_ranger", cloth, X("5a4028"),
         lambda p: (p.hat.end(cloth), p.hat.ring(0, 8, cloth), [p.p.__setitem__((p.hat.u + 8 + x, p.hat.v + 8 + y), (0, 0, 0, 0)) for x in range(1, 7) for y in range(2, 8)], front(["HHHHHHHH", "HhhhhhhH", "hBBBBBBh", "hBBBBBBh", "hBGBBGBh", "hBBBBBBh", "hbbbbbbh", "HbbbbbbH"], {"H": cloth, "h": X("213720"), "B": X("0f120f"), "G": X("c8ff5a"), "b": X("6b4a30")})(p)),
         lambda p: ([p.body.rect(f + i, i, 2, 1, X("7a5836")) for i in range(7)], [p.body.rect(22 - i, i, 2, 1, X("7a5836")) for i in range(7)], p.body.rect(17, 1, 2, 7, X("8a6038")), p.body.rect(17, 0, 2, 1, X("e6e2d4")), p.body.ring(8, 1, X("5a4028"))),
         lambda p: p.leg.ring(4, 1, X("5a4028")), None)

    # The Frost Reaver: ice over dark steel.
    ice, steel = X("a9e2f2"), X("3b5470")
    gear("frost_reaver", steel, ice,
         lambda p: (front(["IIiIIiII", "IiIIIIiI", "SSSSSSSS", "SBBBBBBS", "SBCBBCBS", "SSSBBSSS", "SiSBBSiS", "ISiSSiSI"], {"I": ice, "i": X("6fbcd8"), "S": steel, "B": X("0e1a26"), "C": X("d8fbff")})(p), p.head.ring(0, 1, ice), p.head.end(ice, grain=0.1), [p.hat.px(x, 0, ice) for x in range(0, 32, 2)], [p.hat.px(x, 1, X("d8f6ff")) for x in range(0, 32, 4)], p.hat.end(X("d8f6ff"), x=3, w=2, grain=0.1)),
         lambda p: (p.body.rect(f + 2, 2, 4, 4, ice), p.body.rect(f + 3, 3, 2, 2, WHITE), [p.body.rect(x, 9, 1, 1 + x % 3, ice) for x in range(24)], [p.arm.rect(x, 3, 1, 1 + x % 3, ice) for x in range(16)]),
         lambda p: [p.leg.rect(x, 0, 1, 2 + x % 3, ice) for x in range(16)], lambda p: [p.leg.rect(x, 7, 1, 1 + x % 3, ice) for x in range(16)])

    # The Ember Knight: black plate with fire in the cracks.
    char, fire = X("2a2224"), X("ff8a24")

    def cracks(b, n, p):
        for _ in range(n):
            x, y = p.rng.randrange(b.round), p.rng.randrange(b.h)
            for _ in range(3):
                b.px(x, y, X(p.rng.choice(["ff8a24", "ffc04a", "d84a18"])), grain=0)
                x, y = x + p.rng.choice((0, 1)), y + p.rng.choice((0, 1))

    gear("ember_knight", char, X("4a3a3a"),
         lambda p: (cracks(p.head, 7, p), front(["PPPffPPP", "PPPPPPPP", "PKKKKKKP", "PKFFKFFK", "PKKKKKKP", "PPkPPkPP", "PkPkkPkP", "PPPPPPPP"], {"P": X("3a2e30"), "K": X("120c0d"), "k": X("120c0d"), "F": X("ffc04a"), "f": fire})(p), [b.rect(x, 0, 2, 2, X("6a5250")) for b in (p.hat,) for x in (3, b.left + 3)], p.hat.rect(p.hat.back + 3, 0, 2, 5, fire, grain=0.2), p.hat.end(fire, x=3, w=2, grain=0.2)),
         lambda p: (cracks(p.body, 9, p), cracks(p.arm, 5, p), p.body.rect(f + 3, 3, 2, 3, X("ffc04a"), grain=0.1)),
         lambda p: cracks(p.leg, 5, p), lambda p: p.leg.ring(9, 1, fire))


if __name__ == "__main__":
    for d in ("faces", "skulls", "shirts", "trousers", "shoes", "bosses"):
        os.makedirs(os.path.join(OUT, d), exist_ok=True)
    faces(), skulls(), shirts(), trousers(), shoes(), bosses()
    print(sum(len(f) for _, _, f in os.walk(OUT)), "pictures", file=sys.stderr)
