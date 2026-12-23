#!/usr/bin/env python3
"""Compares the blocks of two copies of a world: every chunk that the first one has must be the
same in the second. For plugins that build by themselves: nothing players had may change.

    python3 tools/land_diff.py <world before> <world after> [most to show]

Set the game rule random_tick_speed to 0 in between, or grass and leaves count too. Only the
overworld is looked at. Exits with 0 if nothing changed. Where the game made new land beside the
old, water, lava, leaves and fences on the rim settle by themselves: the list by kind shows it.
"""

import gzip
import os
import re
import struct
import sys
import zlib


def nbt(data):
    at = 0

    def take(form):
        nonlocal at
        v = struct.unpack_from(">" + form, data, at)
        at += struct.calcsize(">" + form)
        return v[0] if len(v) == 1 else v

    def text():
        nonlocal at
        n = take("H")
        at += n
        return data[at - n:at].decode("utf-8", "replace")

    def value(kind):
        nonlocal at
        if 1 <= kind <= 6:
            return take("bhiqfd"[kind - 1])
        if kind == 7:
            n = take("i")
            at += n
            return data[at - n:at]
        if kind == 8:
            return text()
        if kind == 9:
            k, n = take("b"), take("i")
            return [value(k) for _ in range(n)]
        if kind == 10:
            out = {}
            while (k := take("b")) != 0:
                name = text()
                out[name] = value(k)
            return out
        n = take("i")
        out = struct.unpack_from(f">{n}{'i' if kind == 11 else 'Q'}", data, at)
        at += n * (4 if kind == 11 else 8)
        return out

    take("b")
    text()
    return value(10)


def chunks(world):
    """Where each chunk's data is: {(x, z): (file, offset)}."""
    out = {}
    for folder, _, files in os.walk(world):
        if not folder.endswith("region") or re.search(r"DIM|the_nether|the_end", folder) or "dimensions" in folder and "minecraft/overworld" not in folder.replace(os.sep, "/"):
            continue
        for f in files:
            m = re.fullmatch(r"r\.(-?\d+)\.(-?\d+)\.mca", f)
            if m:
                path = os.path.join(folder, f)
                with open(path, "rb") as h:
                    head = h.read(4096)
                for k in range(len(head) // 4):
                    v = struct.unpack_from(">I", head, k * 4)[0]
                    if v:
                        out[int(m[1]) * 32 + k % 32, int(m[2]) * 32 + k // 32] = (path, (v >> 8) * 4096)
    return out


def load(place):
    with open(place[0], "rb") as h:
        h.seek(place[1])
        n, how = struct.unpack(">IB", h.read(5))
        raw = h.read(n - 1)
    return nbt(zlib.decompress(raw) if how == 2 else gzip.decompress(raw) if how == 1 else raw)


def blocks(chunk):
    """{section y: list of 4096 blocks, or the one block all of it is}."""
    out = {}
    for s in chunk.get("sections", []):
        st = s.get("block_states")
        if not st:
            continue
        names = [(p.get("Name") or p.get("id")) + str(sorted((p.get("Properties") or p.get("properties") or {}).items())) if isinstance(p, dict) else str(p) for p in st["palette"]]
        if "data" not in st:
            out[s["Y"]] = names[0]
            continue
        bits = max(4, (len(names) - 1).bit_length())
        each, mask, got = 64 // bits, (1 << bits) - 1, []
        for word in st["data"]:
            for _ in range(each):
                got.append(names[word & mask])
                word >>= bits
        out[s["Y"]] = got[:4096]
    return out


def main():
    before, after = chunks(sys.argv[1]), chunks(sys.argv[2])
    most = int(sys.argv[3]) if len(sys.argv) > 3 else 20
    changed, looked, gone = [], 0, 0
    for at, place in before.items():
        a = load(place)
        if (a.get("Status") or a.get("status")) != "minecraft:full":
            continue
        looked += 1
        if at not in after:
            gone += 1
            continue
        old, new = blocks(a), blocks(load(after[at]))
        for y in old:
            o, n = old[y], new.get(y)
            if o == n:
                continue
            for k in range(4096):
                p, q = o if isinstance(o, str) else o[k], n if isinstance(n, str) or n is None else n[k]
                if p != q:
                    changed.append((at[0] * 16 + k % 16, y * 16 + k // 256, at[1] * 16 + k // 16 % 16, p, q))
    print(f"{looked} chunks compared, {gone} missing, {len(changed)} blocks changed")
    kinds = {}
    for x, y, z, p, q in changed:
        kinds.setdefault(tuple(str(b).split("[")[0] for b in (p, q)), []).append((x, z))
    for (p, q), at in sorted(kinds.items(), key=lambda kind: -len(kind[1])):
        (x0, x1), (z0, z1) = ((min(v), max(v)) for v in zip(*at))
        print(f"  {len(at)} times {p} is now {q}, x {x0} to {x1}, z {z0} to {z1}")
    for c in changed[:most]:
        print(*c)
    sys.exit(bool(changed or gone or not looked))


main()
