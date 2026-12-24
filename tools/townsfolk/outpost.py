"""Where pillagers have settled: each camp is built of what its land gives."""
import math

import plans
from base import CHAIN, NS, SIDES, Build, Byte, candle, fire, full, lamp, log, mc, pool, put, slab, stairs, trapdoor
from plans import joint, open_ground, tower, who
from shell import beam, fence

DARK = 'dark_oak'


def raider(b, x, y, z, kind='pillager'):
    hand = {'pillager': 'crossbow', 'vindicator': 'iron_axe'}[kind]
    b.entities.append(((x + .5, float(y), z + .5), {'id': mc(kind), 'PersistenceRequired': Byte(1), 'equipment': {'mainhand': {'id': mc(hand), 'count': 1}}}))


def tent(b, x, z, colour):
    for k in range(4):
        for i, y in ((-2, 1), (-1, 2), (0, 3), (1, 2), (2, 1)):
            b.set(x + i, y, z + k, f'{colour}_wool' if (k + i) % 2 or i == 0 else 'gray_wool')
        b.set(x - 1, 1, z + k, 'air'); b.set(x, 1, z + k, 'air'); b.set(x + 1, 1, z + k, 'air'); b.set(x, 2, z + k, 'air')
    for y in (1, 2):
        b.set(x, y, z + 3, fence_of())
    b.set(x - 1, 1, z + 2, 'hay_block[axis=z]'); b.set(x + 1, 1, z + 2, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel', 'LootTable': f'{NS}:chests/food'})


def fence_of():
    return DARK + '_fence'


def camp(s, seed, kind):
    b, x0, x1 = open_ground(s, f'out{seed}', 27, 27)
    r = b.r
    cx, cz = 0, 14
    for x in range(x0, x1 + 1):  # trodden ground, and a fence of sharpened trunks
        for z in range(0, 27):
            m = max(abs(x), abs(z - 13))
            if math.hypot(x, z - 13) < 9 + 2 * math.sin(x * .7) and not s.wet:
                b.set(x, 0, z, b.pick(s.path) if r.random() < .8 else s.soil)
            if m == 13:
                gate = abs(x) <= 2 and z == 0
                broken = r.random() < .06
                if gate or broken:
                    continue
                h = 3 + (x + z) % 2
                b.box(x, 0, z, x, h, z, beam(s) if (x + z) % 5 else f'stripped_{DARK}_log[axis=y]')
    for x in (-3, 3):
        b.box(x, 0, 0, x, 6, 0, f'{DARK}_log[axis=y]')
        b.drape(x, 5, -1, 'gray', 'north') if False else b.drape(x, 5, 1, 'gray', 'south')
    b.box(-3, 6, 0, 3, 6, 0, f'{DARK}_log[axis=x]')
    b.skull(0, 7, 0, 0)
    if kind == 0:  # a watchtower with a wide head
        X, Z, w, H = cx - 3, cz - 3, 7, 15
        own = type('S', (), {})()
        for y in range(0, H + 1):
            for x in range(X, X + w):
                for z in range(Z, Z + w):
                    rim, c = x in (X, X + w - 1) or z in (Z, Z + w - 1), x in (X, X + w - 1) and z in (Z, Z + w - 1)
                    b.set(x, y, z, (f'{DARK}_log[axis=y]' if c else b.pick(s.found) if y < 4 else f'{DARK}_planks' if y % 5 == 0 or (x + z) % 7 == 0 else b.pick(s.up)) if rim else f'{DARK}_planks' if y % 5 == 0 else 'air')
        for x in range(X - 2, X + w + 2):
            for z in range(Z - 2, Z + w + 2):
                m = x in (X - 2, X + w + 1) or z in (Z - 2, Z + w + 1)
                c = x in (X - 2, X + w + 1) and z in (Z - 2, Z + w + 1)
                b.set(x, H, z, f'{DARK}_planks')
                for y in range(H + 1, H + 5):
                    b.set(x, y, z, f'{DARK}_log[axis=y]' if c else (b.pick(s.up) if (x + z) % 3 else fence_of()) if m and y == H + 1 else 'air')
                if m and (abs(x - cx) in (5, 2) or abs(z - cz) in (5, 2)) and not c:
                    b.set(x, H - 1, z, f'{DARK}_stairs[facing={"south" if z == Z - 2 else "north" if z == Z + w + 1 else "east" if x == X - 2 else "west"},half=top,shape=straight,waterlogged=false]')
        shape = s.roof[0]
        from shell import roof
        rk = s.roof[1] if s.roof[1] not in ('hay', 'red_mushroom_block') else DARK
        for k in range(0, 6):  # a hipped roof with a flat top
            for x in range(X - 3 + k, X + w + 3 - k):
                for z in range(Z - 3 + k, Z + w + 3 - k):
                    e = x in (X - 3 + k, X + w + 2 - k) or z in (Z - 3 + k, Z + w + 2 - k)
                    f = 'south' if z == Z - 3 + k else 'north' if z == Z + w + 2 - k else 'east' if x == X - 3 + k else 'west'
                    b.set(x, H + 5 + k, z, stairs(rk, f) if e and k < 5 else full(rk) if k == 5 else 'air' if not e else full(rk))
        for x in (X - 2, X + w + 1):
            for z in range(Z - 2, Z + w + 2):
                b.set(x, H + 5, z, f'{DARK}_log[axis=z]')
        for z in (Z - 2, Z + w + 1):
            for x in range(X - 1, X + w + 1):
                b.set(x, H + 5, z, f'{DARK}_log[axis=x]')
        b.gate(cx, 1, Z, 'south', DARK)
        for y in range(1, H + 1):
            b.set(cx + 2, y, cz + 1, 'ladder[facing=west,waterlogged=false]')
        for f in (0, 5, 10):
            for x, z in ((X, cz), (X + w - 1, cz)) + (((cx, Z),) if f else ()):
                b.set(x, f + 2, z, 'iron_bars'); b.set(x, f + 3, z, 'iron_bars')
            b.set(cx, f + 4, cz, lamp('soul_lantern', True))
            b.set(cx - 2, f + 1, cz + 2, 'barrel[facing=up,open=false]' if f != 5 else 'bookshelf')
        for x in (cx - 1, cx + 1):
            b.drape(x, 8, Z - 1, 'black', 'north')
        b.set(cx, H + 1, cz + 2, 'chest[facing=north,type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/outpost'}); b.set(cx - 1, 6, cz + 2, 'chest[facing=north,type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/guard'})
        t = H
        raider(b, cx, H + 1, cz - 3); raider(b, cx - 3, H + 1, cz); raider(b, cx, 6, cz); raider(b, cx - 1, 1, cz, 'vindicator')
        b.set(cx, H + 4, cz, lamp('soul_lantern', True))
        for q in range(H + 5, H + 10):
            b.set(cx, q, cz, CHAIN)
    else:  # a long house and two scaffolds
        X0, X1, Z0, Z1 = -6, 6, 13, 21
        for x in range(X0, X1 + 1):
            for z in range(Z0, Z1 + 1):
                rim, c = x in (X0, X1) or z in (Z0, Z1), x in (X0, X1) and z in (Z0, Z1)
                b.set(x, 0, z, b.pick(s.found) if rim else f'{DARK}_planks')
                for y in range(1, 5):
                    b.set(x, y, z, 'air' if not rim else f'{DARK}_log[axis=y]' if c or x in (-2, 2) or z == 17 else b.pick(s.found) if y == 1 else b.pick(s.wall))
        class R:  # the land's roof in the raiders' wood
            pass
        from shell import roof
        o = R(); o.roof = ('gable', DARK, s.wood); o.up = s.up; o.frame = f'{DARK}_log'; o.wood = s.wood; o.found = s.found; o.wall = s.wall; o.rugs = s.rugs; o.straw = s.straw
        roof(b, o, X0, Z0, X1, Z1, 5, 'x', 'gable')
        for x in range(X0, X1 + 1):
            for z in (Z0, Z1):
                b.set(x, 5, z, f'{DARK}_log[axis=x]')
        b.gate(0, 1, Z0, 'south', DARK)
        for x, z in ((-4, Z0), (4, Z0), (-4, Z1), (4, Z1), (X0, 15), (X1, 15)):
            b.set(x, 3, z, 'iron_bars')
        for x in (-4, 3):
            b.bed(x, 1, 19, 'south', 'gray')
        b.set(0, 0, 18, 'cobblestone'); b.set(0, 1, 18, fire('soul_campfire'))
        b.set(5, 1, 20, 'chest[facing=north,type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/outpost'}); b.set(-5, 1, 20, 'chest[facing=north,type=single,waterlogged=false]', {'id': 'minecraft:chest', 'LootTable': f'{NS}:chests/guard'})
        b.hang(-3, 4, 17, 'soul_lantern'); b.hang(3, 4, 17, 'soul_lantern')
        for x in (-1, 1):
            b.drape(x, 4, Z0 - 1, 'black', 'north')
        for sd in (-1, 1):
            X, Z, H = sd * 9 - 1, 3, 8
            for x in (X, X + 2):
                for z in (Z, Z + 2):
                    b.box(x, 0, z, x, H, z, f'{DARK}_log[axis=y]')
            for x in range(X - 1, X + 4):
                for z in range(Z - 1, Z + 4):
                    b.set(x, H, z, f'{DARK}_planks')
                    if x in (X - 1, X + 3) or z in (Z - 1, Z + 3):
                        b.set(x, H + 1, z, fence_of())
            for y in range(1, H + 1):
                b.set(X + 1, y, Z + 1, f'{DARK}_planks') if y < H else None
                b.set(X + 1, y, Z, 'ladder[facing=north,waterlogged=false]')
            b.set(X + 1, H + 1, Z, 'air')
            b.set(X + 2, H + 1, Z + 2, lamp('soul_lantern'))
            raider(b, X + 1, H + 1, Z + 1)
        raider(b, -2, 1, 16); raider(b, 2, 1, 16, 'vindicator')
    # Round about: tents, a fire, and somebody who would like to go home.
    if kind == 0:
        tent(b, -9, 3, s.flag); tent(b, 9, 3, 'black'); tent(b, -9, 20, 'black')
        gx, gz = 7, 20
    else:
        tent(b, -9, 14, s.flag) if False else None
        gx, gz = 8, 22
    b.set(-4, 0, 6, 'cobblestone'); b.set(-4, 1, 6, fire()); b.set(-6, 1, 6, log(DARK + '_log', 'z')); b.set(-4, 1, 8, log(DARK + '_log', 'x')); b.set(5, 1, 7, 'target[power=0]'); b.set(5, 2, 7, 'carved_pumpkin[facing=north]')
    g = 3
    for x in range(gx, gx + g + 1):
        for z in range(gz, gz + g + 1):
            rim = x in (gx, gx + g) or z in (gz, gz + g)
            b.set(x, 0, z, f'{DARK}_planks')
            for y in (1, 2):
                b.set(x, y, z, fence_of() if rim else 'air')
            b.set(x, 3, z, slab(DARK))
    b.set(gx + 1, 1, gz, f'{DARK}_fence_gate[facing=north,in_wall=false,open=false,powered=false]')
    b.person(gx + 1, 1, gz + 1, who(s, 'man')); b.person(gx + 2, 1, gz + 2, who(s, 'woman'))
    raider(b, -2, 1, 4); raider(b, 3, 1, 5); raider(b, gx - 1, 1, gz - 1)
    for p in ((0, 1, 0), (0, 2, 0)):
        b.set(*p, 'air')
    b.entities.append(((.5, 6.0, 13.5), {'id': 'minecraft:marker', 'Tags': [f'{NS}.outpost', f'{NS}.style.{s.id}'], 'Rotation': [0.0, 0.0]}))
    return b


def draw(s):
    for k in (0, 1):
        t = f'{s.id}/outpost_{k}'
        camp(s, k, k).save_piece(t)
        pool(f'{s.id}/outpost', t)
    put(f'{NS}/worldgen/structure/{s.id}_outpost', {
        'type': 'minecraft:jigsaw', 'biomes': f'#{NS}:has_structure/{s.id}', 'step': 'surface_structures', 'terrain_adaptation': 'none' if s.wet else 'beard_thin', 'start_pool': f'{NS}:{s.id}/outpost', 'size': 1,
        'spawn_overrides': {'monster': {'bounding_box': 'full', 'spawns': [{'type': 'minecraft:pillager', 'weight': 1, 'count': 1}]}},
        'start_height': {'absolute': 0}, 'project_start_to_heightmap': 'WORLD_SURFACE_WG', 'max_distance_from_center': 80, 'use_expansion_hack': False,
        'flint:level_ground': {'radius': 18, 'max_difference': 14 if s.id == 'highcairn' else 7, 'max_step': 6, 'max_water': 12 if s.wet else 1}})
