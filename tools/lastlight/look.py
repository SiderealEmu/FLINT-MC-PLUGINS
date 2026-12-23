#!/usr/bin/env python3
"""Draws land from a server's saved End: from above, cut through, and which biome is where.

    python3 tools/lastlight/look.py <region folder> <out.png> x0 z0 x1 z1 [slice z]
"""
import collections, io, math, os, struct, sys, zlib

import numpy as np
from PIL import Image

COLOURS = {'end_stone': (221, 223, 165), 'gloam_turf': (69, 38, 115), 'moonmoss': (91, 154, 144), 'dust': (198, 190, 168), 'hushstone': (31, 27, 42), 'star_ore': (150, 200, 255), 'gloam_log': (125, 113, 132), 'gloam_leaves': (110, 60, 170),
           'lumen_cap': (98, 216, 216), 'purpur_block': (170, 126, 170), 'chorus_plant': (94, 57, 94), 'chorus_flower': (150, 120, 150), 'obsidian': (16, 11, 26), 'blackstone': (42, 36, 41), 'tuff': (108, 109, 102), 'calcite': (223, 224, 220),
           'amethyst_block': (134, 98, 191), 'packed_ice': (142, 180, 250), 'blue_ice': (116, 168, 253), 'snow_block': (249, 254, 254), 'sculk': (13, 40, 50), 'bone_block': (229, 225, 207), 'water': (63, 90, 208), 'cherry_leaves': (229, 173, 194),
           'purple_terracotta': (118, 70, 86), 'magenta_terracotta': (150, 88, 108), 'tinted_glass': (44, 38, 46), 'purple_stained_glass': (127, 63, 178), 'magma_block': (142, 63, 31), 'pale_oak_log': (180, 170, 168), 'bedrock': (85, 85, 85)}


def nbt(b):
    i = 0

    def s():
        nonlocal i
        n = struct.unpack_from('>H', b, i)[0]
        i += 2 + n
        return b[i - n:i].decode('utf-8', 'replace')

    def val(t):
        nonlocal i
        if t in (1, 2, 3, 4, 5, 6):
            f, n = {1: ('>b', 1), 2: ('>h', 2), 3: ('>i', 4), 4: ('>q', 8), 5: ('>f', 4), 6: ('>d', 8)}[t]
            i += n
            return struct.unpack_from(f, b, i - n)[0]
        if t in (7, 11, 12):
            n = struct.unpack_from('>i', b, i)[0]
            w = {7: 1, 11: 4, 12: 8}[t]
            i += 4 + n * w
            return np.frombuffer(b, {7: '>i1', 11: '>i4', 12: '>i8'}[t], n, i - n * w)
        if t == 8:
            return s()
        if t == 9:
            k = b[i]
            n = struct.unpack_from('>i', b, i + 1)[0]
            i += 5
            return [val(k) for _ in range(n)]
        d = {}
        while True:
            k = b[i]
            i += 1
            if k == 0:
                return d
            name = s()
            d[name] = val(k)
    i = 1
    s()
    return val(10)


def unpack(d, n, least):
    pal = d['palette']
    if len(pal) == 1 or 'data' not in d:
        return np.zeros(n, int), pal
    bits = max(least, (len(pal) - 1).bit_length())
    per = 64 // bits
    a = d['data'].astype('u8')
    return np.stack([(a >> np.uint64(bits * k)) & np.uint64((1 << bits) - 1) for k in range(per)], 1).reshape(-1)[:n].astype(int), pal


def load(folder, x0, z0, x1, z1):
    """Block names (as numbers into a list), biomes: arrays [x, y, z]."""
    names, index = ['minecraft:air'], {'minecraft:air': 0}
    num = lambda n: index.setdefault(n, len(names)) if n in index else (index.__setitem__(n, len(names)), names.append(n), index[n])[2]
    B = np.zeros((x1 - x0, 256, z1 - z0), 'u2')
    Q = np.zeros(((x1 - x0) // 4, 64, (z1 - z0) // 4), 'u2')
    seen, ents = 0, []
    for rx in range(x0 >> 9, (x1 - 1 >> 9) + 1):
        for rz in range(z0 >> 9, (z1 - 1 >> 9) + 1):
            f = f'{folder}/r.{rx}.{rz}.mca'
            if not os.path.exists(f):
                continue
            raw = open(f, 'rb').read()
            for k in range(1024):
                o = struct.unpack_from('>I', raw, 4 * k)[0]
                cx, cz = rx * 32 + k % 32, rz * 32 + k // 32
                if not o or not (x0 <= cx * 16 < x1 and z0 <= cz * 16 < z1):
                    continue
                p = (o >> 8) * 4096
                n, how = struct.unpack_from('>IB', raw, p)
                d = nbt(zlib.decompress(raw[p + 5:p + 4 + n]) if how == 2 else __import__('gzip').decompress(raw[p + 5:p + 4 + n]) if how == 1 else raw[p + 5:p + 4 + n])
                seen += 1
                ax, az = cx * 16 - x0, cz * 16 - z0
                for sec in d.get('sections', []):
                    y = sec['Y'] * 16
                    if not 0 <= y < 256:
                        continue
                    if 'block_states' in sec:
                        v, pal = unpack(sec['block_states'], 4096, 4)
                        t = np.array([num(q if isinstance(q, str) else q.get('id') or q.get('Name')) for q in pal])
                        B[ax:ax + 16, y:y + 16, az:az + 16] = t[v].reshape(16, 16, 16).transpose(2, 0, 1)
                    if 'biomes' in sec:
                        v, pal = unpack(sec['biomes'], 64, 1)
                        t = np.array([num(q) for q in pal])
                        Q[ax // 4:ax // 4 + 4, y // 4:y // 4 + 4, az // 4:az // 4 + 4] = t[v].reshape(4, 4, 4).transpose(2, 0, 1)
    return B, Q, names, seen


def colour(n):
    s = n.split(':')[1]
    if s in COLOURS:
        return COLOURS[s]
    h = zlib.crc32(s.encode())
    return (90 + h % 120, 90 + (h >> 8) % 120, 90 + (h >> 16) % 120)


def draw(B, Q, names, cut=None, ceil=256):
    lut = np.array([colour(n) for n in names], float)
    V = B[:, :ceil]
    full = V != 0
    top = np.where(full.any(1), ceil - 1 - full[:, ::-1].argmax(1), 0)
    X, Z = np.ogrid[:B.shape[0], :B.shape[2]]
    im = lut[V[X, top, Z]]
    shade = np.clip(1 + (top - np.roll(top, 1, 0)) * .08 + (top - np.roll(top, 1, 1)) * .08, .55, 1.3) * (.55 + top / 300)
    im = np.clip(im * shade[..., None], 0, 255)
    im[~full.any(1)] = (8, 6, 14)
    out = [im.transpose(1, 0, 2)]
    if cut is not None:
        s = lut[B[:, :, cut]]
        s[B[:, :, cut] == 0] = (20, 16, 34)
        out.append(s[:, ::-1].transpose(1, 0, 2))
    return Image.fromarray(np.concatenate(out).astype('u1'))


if __name__ == '__main__':
    folder, out, x0, z0, x1, z1 = sys.argv[1], sys.argv[2], *map(int, sys.argv[3:7])
    B, Q, names, seen = load(folder, x0, z0, x1, z1)
    draw(B, Q, names, int(sys.argv[7]) - z0 if len(sys.argv) > 7 else None).save(out)
    full = B != 0
    top = np.where(full.any(1), 255 - full[:, ::-1].argmax(1), 0)
    print(seen, 'chunks; land', round(float(full.any(1).mean()), 3), 'highest', top.max())
    # The biome where one stands.
    cnt = collections.Counter()
    for x in range(0, B.shape[0], 4):
        for z in range(0, B.shape[2], 4):
            if top[x, z]:
                cnt[names[Q[x // 4, top[x, z] // 4, z // 4]]] += 1
    print({k.split(':')[1]: round(v / sum(cnt.values()), 3) for k, v in cnt.most_common()})
    blocks = collections.Counter(B[full].tolist())
    print({names[k].split(':')[1]: v for k, v in blocks.most_common(60)})
