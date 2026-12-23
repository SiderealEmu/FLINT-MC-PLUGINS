"""The buildings: drawn piece by piece, joined by jigsaw blocks into a different whole each time."""
import json, math

from common import NS, Byte, Canvas, FILES, Double, mc, put

SIDES = {'north': (0, -1), 'south': (0, 1), 'west': (-1, 0), 'east': (1, 0)}
BACK = {'north': 'south', 'south': 'north', 'west': 'east', 'east': 'west'}

CITADEL = {'polished_blackstone_bricks': 14, 'cracked_polished_blackstone_bricks': 4, 'blackstone': 2}
RELIC = {'deepslate_bricks': 10, 'cracked_deepslate_bricks': 4, 'deepslate_tiles': 3}
FOUNDRY = {'tuff_bricks': 9, 'polished_tuff': 3, 'bricks': 2}
QUARTZ = {'quartz_bricks': 9, 'smooth_quartz': 3, 'polished_calcite_bricks': 4}
TOMB = {'red_sandstone': 5, 'cut_red_sandstone': 8, 'smooth_red_sandstone': 4}


class Build(Canvas):
    def chest(self, x, y, z, table, facing='north', kind='chest'):
        s = f'barrel[facing=up,open=false]' if kind == 'barrel' else f'{kind}[facing={facing},type=single,waterlogged=false]'
        self.set(x, y, z, s, {'id': mc('barrel' if kind == 'barrel' else kind), 'LootTable': f'{NS}:chests/{table}'})

    def spawner(self, x, y, z, *mobs):
        """A spawner of one of these; each is an id or a whole entity."""
        ent = [m if isinstance(m, dict) else {'id': mc(m)} for m in mobs]
        self.set(x, y, z, 'spawner', {
            'id': 'minecraft:mob_spawner', 'Delay': 20, 'MinSpawnDelay': 240, 'MaxSpawnDelay': 800, 'SpawnCount': 3, 'MaxNearbyEntities': 6,
            'RequiredPlayerRange': 16, 'SpawnRange': 4, 'SpawnData': {'entity': ent[0]}, 'SpawnPotentials': [{'data': {'entity': e}, 'weight': 1} for e in ent]})

    def mob(self, x, y, z, kind, **data):
        tags = data.pop('tags', None)
        n = {'id': mc(kind), 'PersistenceRequired': Byte(1), **data}
        if tags:
            n['Tags'] = tags
        self.entities.append(((x + .5, float(y), z + .5), n))

    def joint(self, x, y, z, facing, name, target, pool, final, joint='aligned', prio=0):
        o = facing if '_' in facing else facing + '_up'
        self.set(x, y, z, f'jigsaw[orientation={o}]', {'id': 'minecraft:jigsaw', 'name': f'{NS}:{name}', 'target': f'{NS}:{target}', 'pool': f'{NS}:{pool}' if pool else 'minecraft:empty',
                                                       'joint': joint, 'final_state': final if '[' in final else mc(final), 'selection_priority': prio, 'placement_priority': prio})

    def finish(self):
        """Fences, bars and walls take hold of their neighbours, as they would when placed."""
        full = lambda s: s and not any(k in s for k in ('air', 'lantern', 'carpet', 'torch', 'chain', 'slab', 'stairs', 'pane', 'bars', 'fence', '_wall', 'candle', 'chest', 'lava', 'fire', 'banner', 'skull', 'head', 'pot', 'wart[', 'door', 'jigsaw', 'cobweb', 'rail', 'ladder', 'roots', 'fungus', 'rod', 'cluster', 'campfire', 'cauldron', 'lectern', 'button', 'lever', 'plate'))
        for (x, y, z), s in list(self.b.items()):
            base = s.split('[')[0]
            if not (base.endswith('_fence') or base.endswith('_bars') or base.endswith('_pane') or base.endswith('_wall')):
                continue
            kin = '_wall' if base.endswith('_wall') else '_fence' if base.endswith('_fence') else ('_bars', '_pane')
            con = {}
            for d, (dx, dz) in SIDES.items():
                n = self.get(x + dx, y, z + dz)
                con[d] = bool(n and (n.split('[')[0].endswith(kin) or full(n)))
            if kin == '_wall':
                up = self.get(x, y + 1, z)
                straight = (con['north'] and con['south'] and not con['east'] and not con['west']) or (con['east'] and con['west'] and not con['north'] and not con['south'])
                tall = 'tall' if full(up) or (up and up.split('[')[0].endswith('_wall')) else 'low'
                self.b[(x, y, z)] = base + '[' + ','.join(f'{d}={tall if c else "none"}' for d, c in con.items()) + f',up={"false" if straight and not up else "true"},waterlogged=false]'
            else:
                self.b[(x, y, z)] = base + '[' + ','.join(f'{d}={str(c).lower()}' for d, c in con.items()) + ',waterlogged=false]'


def stairs(kind, facing, half='bottom'):
    return f'{kind}_stairs[facing={facing},half={half},shape=straight,waterlogged=false]'


def slab(kind, t='bottom'):
    return f'{kind}_slab[type={t},waterlogged=false]'


HANG = '[hanging=true,waterlogged=false]'
CHAIN = 'iron_chain[axis=y,waterlogged=false]'


def posts(n):
    """Where the pillars of a wall of this length stand: the same from either end."""
    return {15: [4, 10], 23: [3, 7, 11, 15, 19]}.get(n) or list(range(4, n - 3, 4))


def lamps(n):
    return {13: [4, 8], 15: [4, 10], 21: [4, 10, 16]}.get(n) or list(range(4, n - 3, 8))


def windows(c, w, d, wall, kind, low, high):
    """Slits in the middle between the pillars, where the wall is whole and nothing stands before it."""
    for n, put_at in ((w, lambda q, e: (q, e * (d - 1), 0, 1 - 2 * e)), (d, lambda q, e: (e * (w - 1), q, 1 - 2 * e, 0))):
        marks = [0, *posts(n), n - 1]
        for a, b in zip(marks, marks[1:]):
            for e in (0, 1):
                x, z, ix, iz = put_at((a + b) // 2, e)
                if all(c.get(x, y, z) in wall for y in range(low - 1, high + 2)) and all(c.get(x + ix, y, z + iz) == 'air' for y in range(low, high + 1)):
                    c.box(x, low, z, x, high, z, kind)


def room(w, h, d, wall, floor, seed, trim=None, roof=True, light='lantern', base=4):
    """An empty room: outer size w x d, its floor at y = base, h blocks of air above it."""
    c = Build(seed)
    c.box(0, 0, 0, w - 1, base + h + 1, d - 1, 'air')
    c.box(0, 0, 0, w - 1, base - 1, d - 1, wall)
    c.box(0, base, 0, w - 1, base, d - 1, floor)
    c.walls(0, base, 0, w - 1, base + h, d - 1, wall)
    if roof:
        c.box(0, base + h + 1, 0, w - 1, base + h + 1, d - 1, wall)
    if trim:
        for x in (0, w - 1):
            for z in (0, d - 1):
                c.box(x, 0, z, x, base + h + 1, z, trim)
        for x in posts(w):
            for z in (0, d - 1):
                c.box(x, base + 1, z, x, base + h, z, trim)
        for z in posts(d):
            for x in (0, w - 1):
                c.box(x, base + 1, z, x, base + h, z, trim)
    if light and roof:
        for x in lamps(w):
            for z in lamps(d):
                n = max(1, h - 5)
                for k in range(n):
                    c.set(x, base + h - k, z, CHAIN)
                c.set(x, base + h - n, z, light + HANG)
    return c


def door(c, side, at, w, d, prefix, pool, floor, base=4, wide=1, high=3, arch=None, prio=0):
    """An opening in a side, and the joint that says what comes behind it."""
    x, z = {'north': (at, 0), 'south': (at, d - 1), 'west': (0, at), 'east': (w - 1, at)}[side]
    ax, az = (1, 0) if side in ('north', 'south') else (0, 1)
    for k in range(-wide, wide + 1):
        for y in range(1, high + 1):
            c.set(x + ax * k, base + y, z + az * k, 'air')
    if arch:
        for k in (-wide - 1, wide + 1):
            c.box(x + ax * k, base + 1, z + az * k, x + ax * k, base + high, z + az * k, arch)
        for k in range(-wide - 1, wide + 2):
            c.set(x + ax * k, base + high + 1, z + az * k, arch)
    c.joint(x, base, z, side, prefix, prefix, pool, floor, prio=prio)


def battlements(c, x0, z0, x1, z1, y, wall, cap):
    for x in range(x0, x1 + 1):
        for z in range(z0, z1 + 1):
            if x in (x0, x1) or z in (z0, z1):
                c.set(x, y, z, c.pick(wall))
                if (x + z) % 3 != 1:
                    c.set(x, y + 1, z, c.pick(wall))
                    c.set(x, y + 2, z, cap)
                else:
                    c.box(x, y + 1, z, x, y + 2, z, 'air')


POOLS = {}
# These have pits in their floors, or hang, and keep all their depth.
DEEP = ('citadel/bridge', 'reliquary/pit', 'foundry/smelter', 'shrine/shrine')


def settle(c):
    """Leave one layer of a foundation under the floor (y = 4). The land comes up to a piece's lowest layer, so with all
    of it a door would hang four blocks in the air. Air in that layer would be a ditch round the building."""
    down = lambda d: {(x, y - 3, z): v for (x, y, z), v in d.items() if y > 3 or y == 3 and v != 'air'}
    c.b, c.nbt = down(c.b), down(c.nbt)
    c.entities = [((x, y - 3, z), n) for (x, y, z), n in c.entities]


def piece(c, name, pool, weight=1, processors='minecraft:empty'):
    c.finish()
    if name not in DEEP:
        settle(c)
    size = c.save(name, fit=False)
    assert max(size) <= 48, (name, size)
    POOLS.setdefault(pool, []).append({'weight': weight, 'element': {
        'element_type': 'minecraft:single_pool_element', 'location': f'{NS}:{name}', 'processors': processors, 'projection': 'rigid'}})


def structure(name, pool, biomes, spacing, separation, salt, height, size=1, reach=80, adapt='beard_box', spawns=None):
    # The last step of all, so that no pillar, tree or crystal grows through a building.
    put(f'{NS}/worldgen/structure/{name}', {
        'type': 'minecraft:jigsaw', 'biomes': [mc(b) if b in VANILLA else f'{NS}:{b}' for b in biomes], 'step': 'top_layer_modification', 'spawn_overrides': spawns or {},
        'start_pool': f'{NS}:{pool}', 'size': size, 'max_distance_from_center': reach, 'use_expansion_hack': False, 'terrain_adaptation': adapt,
        'start_height': height if isinstance(height, dict) else {'absolute': height}})
    SETS.append((name, spacing, separation, salt))


VANILLA = ('nether_wastes', 'soul_sand_valley', 'crimson_forest', 'warped_forest', 'basalt_deltas')
BOSSES = ('cinder_king', 'pale_abbot', 'slagbeast')
NEW = ('quartz_steppe', 'ashfall', 'sulfur_fens', 'red_dunes', 'charwood', 'mushroom_vault', 'hanging_gardens', 'magma_rifts', 'soulfrost', 'gilded_hollows', 'weeping_spires')
SETS = []


def between(a, b):
    return {'type': 'minecraft:uniform', 'min_inclusive': {'absolute': a}, 'max_inclusive': {'absolute': b}}


# ================================================================ the Cinder Citadel
def citadel():
    P, G = 'citadel', 'polished_blackstone'
    floor = {'polished_blackstone': 8, 'nether_bricks': 3, 'chiseled_polished_blackstone': 1}
    trim = 'polished_basalt[axis=y]'
    # The keep: a throne hall under four towers.
    n, h = 37, 20
    c = room(n, h, n, CITADEL, floor, 'keep', trim, light=None)
    battlements(c, 0, 0, n - 1, n - 1, 4 + h + 2, CITADEL, 'polished_blackstone_brick_wall')
    for k in range(5):  # a hipped roof over the throne
        c.box(9 + k, 26 + k, 9 + k, n - 10 - k, 26 + k, n - 10 - k, {'red_nether_bricks': 4, 'nether_bricks': 2} if k < 4 else 'gilded_blackstone')
    for q in (14, 18, 22):
        for t in (-1, 0, 1):
            for e in (0, n - 1):
                for x, z in ((q + t, e), (e, q + t)):
                    c.box(x, 14, z, x, 18 if t else 19, z, 'orange_stained_glass' if t else 'red_stained_glass')
    for cx in (4, n - 5):
        for cz in (4, n - 5):
            for y in range(4, 40):
                c.disc(cx, y, cz, 4.3, CITADEL, hollow=True)
                if y in (4, 24, 34):
                    c.disc(cx, y, cz, 3.4, 'nether_bricks')
                elif y < 38:
                    c.disc(cx, y, cz, 3.3, 'air')
            for y in range(40, 46):
                c.disc(cx, y, cz, (46 - y) * .85, {'red_nether_bricks': 4, 'nether_bricks': 2})
            c.set(cx, 46, cz, 'gold_block')
            ix, iz = (1 if cx < 10 else -1), (1 if cz < 10 else -1)
            c.box(cx + 3 * ix, 5, cz, cx + 5 * ix, 7, cz, 'air')
            wx, wz = cx - 3 * ix, cz
            for y in range(5, 36):
                c.set(wx, y, wz, f'ladder[facing={"east" if ix > 0 else "west"},waterlogged=false]')
            for y in (9, 16, 28, 37):
                for dx, dz in ((0, -iz * 4), (-ix * 4, -iz)):
                    c.box(cx + dx, y, cz + dz, cx + dx, y + 1, cz + dz, 'iron_bars')
            # from the tower one steps out on the roof
            c.box(cx + 4 * ix, 26, cz, cx + 4 * ix, 27, cz, 'air')
            c.set(cx + 3 * ix, 25, cz, stairs('nether_brick', 'east' if ix > 0 else 'west'))
            c.set(cx, 33, cz, 'lantern' + HANG)
            c.set(cx, 23, cz, 'lantern' + HANG)
            c.chest(cx, 35, cz - iz * 2, 'citadel', 'south')
            c.mob(cx, 25, cz, 'blaze' if ix > 0 else 'wither_skeleton', tags=['emberdeep_guard'])
    # columns, carpet, dais and throne
    for z in range(10, n - 9, 6):
        for x in (11, n - 12):
            c.box(x - 1, 5, z - 1, x + 1, 5, z + 1, 'chiseled_polished_blackstone')
            c.box(x, 6, z, x, 4 + h, z, 'polished_basalt[axis=y]')
            c.box(x - 1, 3 + h, z - 1, x + 1, 4 + h, z + 1, 'polished_blackstone_bricks')
            for dx, f in ((-1, 'west'), (1, 'east')):
                c.set(x + dx, 9, z, 'shroomlight')
                c.set(x + dx, 8, z, stairs('polished_blackstone', 'east' if dx < 0 else 'west', 'top'))
    m = n // 2
    c.box(m - 1, 4, 1, m + 1, 4, n - 2, 'red_nether_bricks')
    for k in range(3):
        c.box(m - 6 + k, 5 + k, m - 6 + k, m + 6 - k, 5 + k, m + 6 - k, 'polished_blackstone_bricks')
        for t in range(-6 + k, 7 - k):
            c.set(m + t, 5 + k, m - 6 + k, stairs('polished_blackstone_brick', 'south'))
            c.set(m + t, 5 + k, m + 6 - k, stairs('polished_blackstone_brick', 'north'))
            c.set(m - 6 + k, 5 + k, m + t, stairs('polished_blackstone_brick', 'east'))
            c.set(m + 6 - k, 5 + k, m + t, stairs('polished_blackstone_brick', 'west'))
    c.box(m - 1, 7, m - 1, m + 1, 7, m + 1, 'gilded_blackstone')
    altar(c, m, 8, m, 'gilded_blackstone')
    for dx, dz in ((-9, -9), (9, 9), (-9, 9), (9, -9)):
        c.set(m + dx, 5, m + dz, 'soul_sand')
        c.set(m + dx, 6, m + dz, 'soul_campfire[facing=north,lit=true,signal_fire=false,waterlogged=false]')
        c.set(m + dx, 4 + h, m + dz, 'glowstone')
    for x in (m - 8, m + 8):
        for k in range(1, 7):
            c.set(x, 4 + h - k, m, CHAIN)
        c.box(x - 1, h - 3, m - 1, x + 1, h - 3, m + 1, 'gold_block')
        c.set(x, h - 4, m, 'lantern' + HANG)
    for s in SIDES:
        door(c, s, m, n, n, P + '/way', P + '/ways', 'red_nether_bricks', wide=2, high=6, arch='gilded_blackstone', prio=5)
    piece(c, 'citadel/keep', P + '/keep')

    # Ways: what stands between the keep and what comes after, with rooms on both sides.
    def way(name, seed, weight, draw, roof=True, length=21):
        w, hh = 15, 8
        c = room(w, hh, length, CITADEL, floor, seed, trim, roof=roof)
        c.box(w // 2 - 1, 4, 0, w // 2 + 1, 4, length - 1, 'red_nether_bricks')
        draw(c, w, length)
        if roof:
            battlements(c, 0, 0, w - 1, length - 1, 4 + hh + 2, CITADEL, 'polished_blackstone_brick_wall')
        else:
            battlements(c, 0, 0, w - 1, length - 1, 4 + hh - 1, CITADEL, 'polished_blackstone_brick_wall')
        for s, at, pool in (('north', w // 2, '/ways2'), ('south', w // 2, '/ways2')):
            door(c, s, at, w, length, P + '/way', P + pool, 'red_nether_bricks', wide=2, high=6 if roof else 5, arch='gilded_blackstone', prio=3)
        for s in ('west', 'east'):
            door(c, s, length // 2, w, length, P + '/room', P + '/rooms', 'polished_blackstone', wide=1, high=3)
        windows(c, w, length, CITADEL, 'iron_bars', 8, 9)
        for pool in ('/ways', '/ways2'):
            piece(c, name, P + pool, weight) if pool == '/ways' else POOLS.setdefault(P + pool, []).append(POOLS[P + '/ways'][-1])

    def hall(c, w, l):
        for z in (4, l - 5):
            for x in (3, w - 4):
                c.box(x, 5, z, x, 12, z, 'polished_basalt[axis=y]')
        c.mob(5, 5, 6, 'piglin', IsImmuneToZombification=Byte(1), tags=['emberdeep_guard'])
        c.mob(9, 5, 14, 'piglin_brute', IsImmuneToZombification=Byte(1), tags=['emberdeep_guard'])
    way('citadel/hall', 'hall', 3, hall)

    def court(c, w, l):
        for x in (2, 3, w - 4, w - 3):
            for z in list(range(3, 8)) + list(range(l - 8, l - 3)):
                c.set(x, 4, z, 'soul_sand')
                c.set(x, 5, z, f'nether_wart[age={c.r.randint(0, 3)}]')
        for z in (2, l - 3):
            for x in (2, w - 3):
                c.box(x, 5, z, x, 7, z, 'polished_blackstone_brick_wall')
                c.set(x, 8, z, 'lantern[hanging=false,waterlogged=false]')
        c.mob(4, 5, 5, 'hoglin', IsImmuneToZombification=Byte(1))
    way('citadel/court', 'court', 2, court, roof=False)

    def bridge(c, w, l):
        for z in range(4, l - 4):
            for x in range(1, w - 1):
                if not 5 <= x <= w - 6 and not l // 2 - 2 <= z <= l // 2 + 2:
                    c.box(x, 1, z, x, 4, z, 'air')
                    c.box(x, 1, z, x, 2, z, 'lava')
        for z in (3, l - 4):
            c.set(4, 5, z, 'polished_blackstone_brick_wall')
            c.set(w - 5, 5, z, 'polished_blackstone_brick_wall')
        c.mob(7, 5, 10, 'wither_skeleton', tags=['emberdeep_guard'])
    way('citadel/bridge', 'bridge', 2, bridge)

    # Ends of the ways: gatehouse towers.
    for v in range(2):
        t = 15
        c = room(t, 16, t, CITADEL, floor, f'gate{v}', trim, light=None)
        c.box(1, 12, 1, t - 2, 12, t - 2, 'nether_bricks')
        for y in range(5, 22):  # out on the roof
            c.set(1, y, 2, 'ladder[facing=east,waterlogged=false]')
        battlements(c, 0, 0, t - 1, t - 1, 22, CITADEL, 'polished_blackstone_brick_wall')
        for x, z in ((4, 4), (10, 10)):
            c.set(x, 11, z, 'lantern' + HANG)
            c.set(x, 20, z, 'lantern' + HANG)
        door(c, 'north', 7, t, t, P + '/way', None, 'red_nether_bricks', wide=2, high=6, arch='gilded_blackstone')
        if v:
            c.box(6, 5, t - 1, 8, 8, t - 1, 'air')
        else:
            c.box(5, 6, t - 1, 9, 9, t - 1, 'iron_bars')
        windows(c, t, t, CITADEL, 'iron_bars', 15, 17)
        c.spawner(7, 13, 7, 'wither_skeleton' if v else 'blaze')
        c.chest(10, 13, 3, 'citadel', 'west')
        c.chest(3, 13, 10, 'citadel_arms', 'east')
        piece(c, f'citadel/gate{v + 1}', P + '/ends')
    POOLS[P + '/ways2'] += [dict(e, weight=3) for e in POOLS[P + '/ends']]

    # Rooms.
    def side(name, w, d, draw, weight=1, h=6):
        c = room(w, h, d, CITADEL, floor, name, trim)
        draw(c, w, d)
        door(c, 'north', w // 2, w, d, P + '/room', None, 'polished_blackstone')
        windows(c, w, d, CITADEL, 'iron_bars', 7, 8)
        battlements(c, 0, 0, w - 1, d - 1, 4 + h + 2, CITADEL, 'polished_blackstone_brick_wall')
        piece(c, 'citadel/' + name, P + '/rooms', weight)

    def armoury(c, w, d):
        for z in (3, 7):
            for x in (1, w - 2):
                c.box(x, 5, z, x, 5, z + 2, 'polished_blackstone')
                c.box(x, 6, z, x, 6, z + 2, 'iron_bars')
        c.set(w // 2, 5, d - 3, 'anvil[facing=west]')
        c.set(w // 2 - 2, 5, d - 3, 'smithing_table')
        c.set(w // 2 + 2, 5, d - 3, 'blast_furnace[facing=north,lit=false]', {'id': 'minecraft:blast_furnace'})
        c.chest(1, 5, d - 2, 'citadel_arms', 'east')
        c.chest(w - 2, 5, d - 2, 'citadel_arms', 'west')
        c.mob(w // 2, 5, 5, 'piglin_brute', IsImmuneToZombification=Byte(1), tags=['emberdeep_guard'])
    side('armoury', 13, 13, armoury)

    def kitchen(c, w, d):
        for x in range(2, w - 2, 2):
            c.set(x, 5, d - 2, 'smoker[facing=north,lit=true]' if x % 4 else 'furnace[facing=north,lit=true]', {'id': 'minecraft:smoker' if x % 4 else 'minecraft:furnace'})
        c.box(4, 5, 5, w - 5, 5, 7, slab('crimson', 'top'))
        c.set(2, 5, 3, 'lava_cauldron')
        c.set(3, 5, 3, 'cauldron')
        for y in (5, 6):
            c.chest(w - 2, y, 4, 'pantry', kind='barrel')
            c.chest(w - 2, y, 6, 'pantry', kind='barrel')
        c.mob(6, 5, 9, 'piglin', IsImmuneToZombification=Byte(1))
    side('kitchen', 13, 13, kitchen)

    def library(c, w, d):
        for z in range(3, d - 2, 3):
            for x in list(range(1, 5)) + list(range(w - 5, w - 1)):
                c.box(x, 5, z, x, 7, z, 'bookshelf')
        c.set(w // 2, 5, d - 4, 'enchanting_table', {'id': 'minecraft:enchanting_table'})
        c.set(w // 2, 5, d - 2, 'lectern[facing=north,has_book=false,powered=false]', {'id': 'minecraft:lectern'})
        c.chest(1, 5, 4, 'citadel_books', 'south')
        c.mob(w // 2, 5, 6, 'wither_skeleton', tags=['emberdeep_guard'])
    side('library', 15, 15, library, h=7)

    def cells(c, w, d):
        for z in range(3, d - 1, 4):
            c.box(1, 5, z, 4, 10, z, CITADEL)
            c.box(w - 5, 5, z, w - 2, 10, z, CITADEL)
        c.box(4, 5, 3, 4, 10, d - 2, 'iron_bars')
        c.box(w - 5, 5, 3, w - 5, 10, d - 2, 'iron_bars')
        c.box(4, 5, d - 3, 4, 6, d - 3, 'air')
        for z in range(5, d - 2, 4):
            c.box(4, 5, z, 4, 6, z, 'air')
            c.set(2, 5, z, 'bone_block[axis=x]')
            c.set(w - 3, 5, z, 'skeleton_skull[powered=false,rotation=5]', {'id': 'minecraft:skull'})
        for z in (4, 10):
            c.set(w // 2, 10, z, 'lantern' + HANG)
        c.chest(1, 5, d - 2, 'citadel', 'east')
        c.spawner(w // 2, 5, d - 3, 'skeleton', 'wither_skeleton')
    side('cells', 13, 15, cells)

    def stable(c, w, d):
        c.box(1, 4, 1, w - 2, 4, d - 2, {'crimson_nylium': 3, 'netherrack': 1, 'coarse_dirt': 1})
        for z in (5, 9):
            c.box(1, 5, z, 4, 5, z, 'crimson_fence')
            c.box(w - 5, 5, z, w - 2, 5, z, 'crimson_fence')
        c.set(2, 5, 3, 'crimson_fungus')
        c.set(w - 3, 5, 7, 'crimson_roots')
        for q in ((3, 7), (w - 4, 7), (6, 10)):
            c.mob(q[0], 5, q[1], 'hoglin', IsImmuneToZombification=Byte(1))
        c.chest(w // 2, 5, d - 2, 'pantry', 'north')
    side('stable', 13, 13, stable)

    def vault(c, w, d):
        c.box(3, 4, 4, w - 4, 4, d - 4, 'lava')
        c.box(5, 4, 6, w - 6, 4, d - 6, 'gilded_blackstone')
        for x in (5, w - 6):
            c.box(x, 5, d // 2, x, 8, d // 2, 'gold_block')
        c.chest(w // 2, 5, d // 2, 'citadel_treasure', 'north')
        c.spawner(w // 2, 8, d // 2, 'magma_cube')
        c.box(1, 4, 1, 1, 4, d - 2, 'magma_block')
    side('vault', 13, 13, vault)

    structure('cinder_citadel', P + '/keep', ['nether_wastes', 'ashfall', 'charwood', 'basalt_deltas', 'red_dunes', 'crimson_forest'], 22, 9, 641180331, between(34, 46), size=5, reach=110)


def altar(c, x, y, z, ring):
    """Where a boss is called: a lodestone on crying obsidian (the plugin knows it by that)."""
    c.set(x, y - 1, z, 'crying_obsidian')
    c.set(x, y, z, 'lodestone')
    for dx, dz in ((-1, -1), (1, 1), (-1, 1), (1, -1)):
        c.set(x + dx, y, z + dz, 'candle[candles=3,lit=true,waterlogged=false]')


# ================================================================ the Pale Reliquary
def reliquary():
    P = 'reliquary'
    floor = {'polished_deepslate': 7, 'deepslate_tiles': 4, 'soul_soil': 1}
    trim = 'chiseled_deepslate'

    def hub(name, seed, draw, w, d, h, pool, weight=1, exits=SIDES):
        c = room(w, h, d, RELIC, floor, seed, trim, light='soul_lantern')
        draw(c, w, d)
        for s in exits:
            deep = s == 'south'  # this way always leads to the sanctum
            door(c, s, (w if s in ('north', 'south') else d) // 2, w, d, P + '/hall', P + ('/procession' if deep else '/halls'), 'polished_deepslate', wide=1, high=4, arch='chiseled_deepslate', prio=5 if deep else 0)
        piece(c, 'reliquary/' + name, pool, weight)

    def start(c, w, d):
        for x in (6, w - 7):
            for z in (6, d - 7):
                c.box(x, 5, z, x, 4 + 12, z, 'bone_block[axis=y]')
        c.box(w // 2 - 2, 4, d // 2 - 2, w // 2 + 2, 4, d // 2 + 2, 'soul_sand')
        c.box(w // 2, 5, d // 2, w // 2, 7, d // 2, 'soul_soil')
        c.set(w // 2, 8, d // 2, 'soul_fire')
        for q in ((4, 11), (w - 5, 11), (11, 4)):
            c.mob(q[0], 5, q[1], 'vindicator', tags=['emberdeep_guard'])
    hub('nave', 'nave', start, 25, 25, 12, P + '/start')

    # Corridors of different kinds.
    def corridor(name, draw, weight, length=17, pool='/halls', behind='/cells'):
        w = 9
        c = room(w, 5, length, RELIC, floor, name, trim, light='soul_lantern')
        draw(c, w, length)
        for s in ('north', 'south'):
            door(c, s, w // 2, w, length, P + '/hall', P + (pool if s == 'north' else behind), 'polished_deepslate', high=4, arch='chiseled_deepslate', prio=4 if behind != '/cells' else 0)
        piece(c, 'reliquary/' + name, P + pool, weight)

    def bones(c, w, l):
        for z in range(3, l - 2, 3):
            for x in (1, w - 2):
                c.box(x, 5, z, x, 6, z, 'bone_block[axis=y]')
                c.set(x, 7, z, 'skeleton_skull[powered=false,rotation=0]', {'id': 'minecraft:skull'})
        c.mob(4, 5, 8, 'skeleton', tags=['emberdeep_guard'])
    corridor('ossuary', bones, 3)

    def pit(c, w, l):
        c.box(1, 1, 5, w - 2, 4, l - 6, 'air')
        c.box(1, 0, 5, w - 2, 0, l - 6, 'soul_soil')
        for z in range(5, l - 5):
            c.set(1 + c.r.randint(0, w - 3), 1, z, 'soul_fire')
        c.box(4, 4, 5, 4, 4, l - 6, 'polished_deepslate')
        c.box(1, 1, 5, 1, 4, 5, 'ladder[facing=south,waterlogged=false]')
        c.box(w - 2, 1, l - 6, w - 2, 4, l - 6, 'ladder[facing=north,waterlogged=false]')
    corridor('pit', pit, 2)

    def pews(c, w, l):
        for z in range(4, l - 3, 2):
            c.box(1, 5, z, 2, 5, z, stairs('deepslate_tile', 'north'))
            c.box(w - 3, 5, z, w - 2, 5, z, stairs('deepslate_tile', 'north'))
        c.mob(4, 5, 5, 'evoker', tags=['emberdeep_guard'])
        c.chest(1, 5, 2, 'reliquary', 'south')
    corridor('chapel', pews, 2)

    def procession(c, w, l):
        for z in range(3, l - 2, 5):
            for x in (1, w - 2):
                c.set(x, 5, z, 'polished_deepslate')
                c.set(x, 6, z, 'candle[candles=4,lit=true,waterlogged=false]')
        c.box(w // 2, 4, 1, w // 2, 4, l - 2, 'polished_calcite')
        c.mob(3, 5, 8, 'vindicator', tags=['emberdeep_guard'])
        c.mob(5, 5, 12, 'vindicator', tags=['emberdeep_guard'])
    corridor('procession', procession, 1, pool='/procession', behind='/sanctum')

    def cell(name, draw, w=15, d=15, h=7, weight=1, pool='/cells'):
        c = room(w, h, d, RELIC, floor, name, trim, light='soul_lantern')
        draw(c, w, d)
        door(c, 'north', w // 2, w, d, P + '/hall', None, 'polished_deepslate', high=4, arch='chiseled_deepslate')
        piece(c, 'reliquary/' + name, P + pool, weight)

    def tombs(c, w, d):
        for x in (3, 7, 11):
            c.box(x - 1, 5, 8, x + 1, 5, 11, 'polished_deepslate')
            c.box(x - 1, 6, 8, x + 1, 6, 11, slab('polished_deepslate'))
        c.chest(7, 5, 13, 'reliquary', 'north')
        c.spawner(7, 5, 6, 'stray', 'skeleton')
    cell('tombs', tombs, weight=2)

    def study(c, w, d):
        for x in range(1, w - 1):
            if x % 4:
                c.box(x, 5, d - 2, x, 8, d - 2, 'bookshelf')
        c.set(7, 5, 8, 'lectern[facing=north,has_book=false,powered=false]', {'id': 'minecraft:lectern'})
        c.set(4, 5, 8, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'})
        c.chest(10, 5, 8, 'reliquary_books', 'north')
        c.mob(7, 5, 5, 'evoker', tags=['emberdeep_guard'])
        c.mob(5, 5, 5, 'vindicator', tags=['emberdeep_guard'])
    cell('study', study)

    def sanctum(c, w, d):
        m = w // 2
        for a in range(8):
            x, z = m + round(math.cos(a * math.pi / 4) * 8), m + round(math.sin(a * math.pi / 4) * 8)
            c.box(x, 5, z, x, 16, z, 'polished_deepslate')
            c.set(x, 9, z, 'sea_lantern')
        for k, r in enumerate((5.2, 4.2, 3.2)):
            c.disc(m, 5 + k, m, r, {'packed_ice': 3, 'calcite': 5, 'polished_calcite': 3})
        altar(c, m, 8, m, 'calcite')
        for x in (2, w - 3):
            c.chest(x, 5, d - 3, 'reliquary_treasure', 'north')
        for q in ((5, 5), (w - 6, 5)):
            c.mob(q[0], 5, q[1], 'vindicator', tags=['emberdeep_guard'])
    cell('sanctum', sanctum, 25, 25, 12, pool='/sanctum')
    structure('pale_reliquary', P + '/start', ['soul_sand_valley', 'soulfrost', 'weeping_spires', 'warped_forest'], 20, 8, 218804417, between(36, 58), size=6, reach=100,
              adapt='encapsulate')


# ================================================================ the Ember Foundry
def foundry():
    P = 'foundry'
    floor = {'waxed_cut_copper': 5, 'polished_tuff': 4, 'waxed_exposed_cut_copper': 2}
    trim = 'waxed_copper_block'

    def smelter(c, w, d):
        m = w // 2
        for y in range(1, 24):
            c.disc(m, y, m, 5.4, {'bricks': 7, 'mud_bricks': 2}, hollow=True)
            c.disc(m, y, m, 4.4, 'lava' if y < 15 else 'air')
        for a, b in ((5, 0), (4, 3), (3, 4), (0, 5)):
            for x, z in {(m + a * i, m + b * k) for i in (-1, 1) for k in (-1, 1)}:
                c.box(x, 6, z, x, 9, z, 'orange_stained_glass')
        c.disc(m, 24, m, 5.4, 'waxed_copper_grate[waterlogged=false]', hollow=True)
        for x, z in ((3, 3), (w - 4, 3), (3, d - 4), (w - 4, d - 4)):
            c.box(x, 5, z, x, 12, z, 'waxed_exposed_copper')
            c.set(x, 13, z, 'waxed_copper_bulb[lit=true,powered=false]')
        c.chest(2, 5, m, 'foundry', 'east')
        c.mob(3, 5, 5, 'blaze', tags=['emberdeep_guard'])
        c.mob(w - 4, 5, d - 6, 'blaze', tags=['emberdeep_guard'])
    w = 23
    c = room(w, 18, w, FOUNDRY, floor, 'smelter', trim, light=None)
    smelter(c, w, w)
    for s in SIDES:  # the core always stands behind the south door
        door(c, s, 5, w, w, P + '/line', P + ('/core' if s == 'south' else '/lines'), 'waxed_cut_copper', wide=1, high=4, arch='waxed_chiseled_copper', prio=5 if s == 'south' else 0)
    windows(c, w, w, FOUNDRY, 'orange_stained_glass', 12, 18)
    piece(c, 'foundry/smelter', P + '/start')

    def line(name, draw, end=False, w=13, d=17, h=7, weight=2, pool='/lines'):
        c = room(w, h, d, FOUNDRY, floor, 'f' + name, trim, light=None)
        for x, z in ((3, 4), (w - 4, 4), (3, d - 5), (w - 4, d - 5)):
            c.set(x, 4 + h, z, 'waxed_copper_bulb[lit=true,powered=false]')
        draw(c, w, d)
        door(c, 'north', w // 2, w, d, P + '/line', P + '/lines' if not end else None, 'waxed_cut_copper', high=4, arch='waxed_chiseled_copper')
        if not end:
            door(c, 'south', w // 2, w, d, P + '/line', P + '/lines', 'waxed_cut_copper', high=4, arch='waxed_chiseled_copper')
        windows(c, w, d, FOUNDRY, 'orange_stained_glass', 8, 9)
        top = 5 + h  # a skylight over the work
        c.box(5, top, 5, w - 6, top + 1, d - 7, 'air')
        c.walls(4, top + 1, 4, w - 5, top + 1, d - 6, 'orange_stained_glass')
        for x in (4, w - 5):
            for z in (4, d - 6):
                c.set(x, top + 1, z, trim)
        c.box(4, top + 2, 4, w - 5, top + 2, d - 6, 'waxed_cut_copper')
        for x in (2, w - 3):  # chimneys
            for y in range(5 + h + 1, 5 + h + 6):
                c.set(x, y, d - 3, 'bricks')
            c.set(x, 5 + h + 6, d - 3, 'campfire[facing=north,lit=true,signal_fire=false,waterlogged=false]')
        piece(c, 'foundry/' + name, P + pool, weight)

    def channel(c, w, d):
        for x in (2, w - 3):
            c.box(x, 4, 2, x, 4, d - 3, 'lava')
            c.box(x, 3, 2, x, 3, d - 3, 'bricks')
            for z in range(3, d - 3, 4):
                c.set(x + (1 if x < 5 else -1), 5, z, 'blast_furnace[facing=%s,lit=true]' % ('east' if x < 5 else 'west'), {'id': 'minecraft:blast_furnace'})
        c.mob(6, 5, 8, 'magma_cube', Size=1)
    line('channel', channel)

    def press(c, w, d):
        for z in (5, 11):
            for x in (2, w - 3):
                c.box(x, 9, z, x, 11, z, 'waxed_weathered_copper')
                c.set(x, 8, z, 'piston[extended=false,facing=down]')
                c.set(x, 5, z, 'heavy_weighted_pressure_plate[power=0]')
        c.set(2, 5, 8, 'anvil[facing=north]')
        c.set(w - 3, 5, 8, 'crafter[crafting=false,orientation=west_up,triggered=false]', {'id': 'minecraft:crafter'})
        c.chest(1, 5, 2, 'foundry', 'south')
        c.mob(6, 5, 8, 'piglin', IsImmuneToZombification=Byte(1), tags=['emberdeep_guard'])
    line('press', press)

    def store(c, w, d):
        for x in (2, 3, w - 4, w - 3):
            for z in range(4, d - 3, 3):
                b = c.r.choice(['raw_iron_block', 'raw_copper_block', 'coal_block', 'barrel', 'barrel'])
                c.chest(x, 5, z, 'foundry_stores', kind='barrel') if b == 'barrel' and c.r.random() < .5 else c.set(x, 5, z, 'barrel[facing=up,open=false]' if b == 'barrel' else b)
                if c.r.random() < .5:
                    c.set(x, 6, z, 'raw_copper_block')
        c.spawner(w // 2, 5, d - 4, 'blaze')
    line('store', store, end=True)

    def core(c, w, d):
        m, k = w // 2, d // 2
        c.box(m - 3, 4, k - 3, m + 3, 4, k + 3, 'magma_block')
        c.box(m - 2, 5, k - 2, m + 2, 5, k + 2, 'waxed_cut_copper')
        altar(c, m, 6, k, 'waxed_cut_copper')
        for x in (m - 4, m + 4):
            for z in (k - 4, k + 4):
                c.box(x, 5, z, x, 11, z, 'waxed_oxidized_copper')
                c.set(x, 12, z, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
        c.chest(1, 5, d - 2, 'foundry_treasure', 'east')
        c.chest(w - 2, 5, d - 2, 'foundry_treasure', 'west')
    line('core', core, end=True, w=17, d=17, h=10, pool='/core')
    structure('ember_foundry', P + '/start', ['gilded_hollows', 'magma_rifts', 'ashfall', 'basalt_deltas', 'quartz_steppe'], 22, 9, 73650214, between(33, 48), size=5, reach=90)


# ================================================================ single buildings
def observatory():
    n = 27
    m = n // 2
    c = Build('observatory')
    c.box(0, 0, 0, n - 1, 27, n - 1, 'air')
    for y in range(0, 5):
        c.disc(m, y, m, 12.8, QUARTZ)
    c.disc(m, 4, m, 10.8, {'polished_diorite': 5, 'smooth_quartz': 4, 'calcite': 2})
    for y in range(5, 13):
        c.disc(m, y, m, 11.6, QUARTZ, hollow=True)
    for a in range(12):
        x, z = m + round(math.cos(a * math.pi / 6) * 12), m + round(math.sin(a * math.pi / 6) * 12)
        c.box(x, 1, z, x, 13, z, 'quartz_pillar[axis=y]')
        c.set(x, 14, z, 'pearlescent_froglight[axis=y]')
    # The dome: ribs of quartz with glass between, closed to the top.
    reach = [math.sqrt(11.6 ** 2 - (y * .98) ** 2) for y in range(12)] + [0]
    for y in range(12):
        for x in range(-12, 13):
            for z in range(-12, 13):
                far = math.hypot(x, z)
                if far <= reach[y] and far > min(reach[y] - 1, reach[y + 1] - 1):
                    turn = math.degrees(math.atan2(z, x)) % 45
                    rib = min(turn, 45 - turn) * math.pi / 180 * far < .6
                    c.set(m + x, 13 + y, m + z, 'purple_stained_glass' if far < 4 else c.pick(QUARTZ) if rib or y == 0 else c.pick({'light_blue_stained_glass': 5, 'white_stained_glass': 1}))
    c.set(m, 25, m, 'pearlescent_froglight[axis=y]')
    # the great lens
    c.box(m - 1, 5, m - 1, m + 1, 5, m + 1, 'chiseled_quartz_block')
    c.box(m, 6, m, m, 8, m, 'amethyst_block')
    for k in range(6):
        c.box(m, 7 + k, m - 2 + k, m, 7 + k, m - 1 + k, 'waxed_copper_block')
    c.set(m, 12, m + 5, 'tinted_glass')
    for a in (1, 2, 4, 5):
        x, z = m + round(math.cos(a * math.pi / 3) * 8), m + round(math.sin(a * math.pi / 3) * 8)
        c.box(x, 5, z, x, 7, z, 'bookshelf')
    c.set(m - 7, 5, m, 'cartography_table')
    c.set(m + 7, 5, m, 'enchanting_table', {'id': 'minecraft:enchanting_table'})
    c.box(m - 1, 5, 0, m + 1, 8, 2, 'air')
    c.chest(m + 5, 5, m + 7, 'observatory', 'north')
    c.chest(m - 5, 5, m + 7, 'observatory', 'north')
    for q in ((m - 4, m - 5), (m + 4, m - 5), (m, m + 6)):
        c.mob(q[0], 5, q[1], 'piglin', IsImmuneToZombification=Byte(1), tags=['emberdeep_scholar'])
    piece(c, 'observatory/dome', 'observatory')
    structure('glass_observatory', 'observatory', ['quartz_steppe', 'weeping_spires', 'soulfrost'], 17, 6, 990341276, between(38, 60))


def barrow():
    n = 21
    m = n // 2
    c = room(n, 7, n, TOMB, {'smooth_red_sandstone': 5, 'red_sand': 2, 'orange_terracotta': 2}, 'barrow', 'bone_block[axis=y]', light=None)
    for x in range(n):  # a pale band under the roof
        for z in range(n):
            if x in (0, n - 1) or z in (0, n - 1):
                c.set(x, 11, z, 'cut_sandstone')
    for k in range(6):
        c.box(k, 12 + k, k, n - 1 - k, 12 + k, n - 1 - k, TOMB)
        if k < 5:
            c.box(k + 1, 12 + k, k + 1, n - 2 - k, 12 + k, n - 2 - k, 'red_sand' if 0 < k < 3 else 'red_sandstone')
    for x in range(4, n - 3, 4):
        for z in (4, n - 5):
            c.box(x, 5, z, x, 11, z, 'bone_block[axis=y]')
            c.set(x, 8, z + (1 if z < m else -1), 'ochre_froglight[axis=y]')
    for x, z in ((3, m), (n - 4, m), (m, n - 4)):
        c.box(x - 1, 5, z - 1, x + 1, 5, z + 1, 'cut_red_sandstone')
        c.box(x - 1, 6, z - 1, x + 1, 6, z + 1, slab('cut_red_sandstone'))
    for i in range(9):
        x, z = c.r.randint(6, n - 7), c.r.randint(6, n - 7)
        c.set(x, 4, z, 'suspicious_sand[dusted=0]', {'id': 'minecraft:brushable_block', 'LootTable': f'{NS}:archaeology/barrow'})
    c.box(m - 1, 5, 0, m + 1, 8, 0, 'air')
    for x in (m - 2, m + 2):
        c.box(x, 5, 0, x, 8, 0, 'gold_block')
    c.spawner(m, 5, m, 'husk', 'parched')
    c.chest(m, 5, n - 2, 'barrow', 'north')
    c.chest(1, 5, n - 2, 'barrow', 'east')
    piece(c, 'barrow/tomb', 'barrow')
    structure('bone_barrow', 'barrow', ['red_dunes', 'soul_sand_valley'], 15, 5, 445019283, between(36, 56))


def tower():
    n = 15
    m = n // 2
    for v, (wall, light, wood) in enumerate((({'nether_bricks': 6, 'cracked_nether_bricks': 3, 'red_nether_bricks': 1}, 'lantern', 'crimson'), ({'tuff_bricks': 5, 'mossy_cobblestone': 2, 'cobbled_deepslate': 2}, 'soul_lantern', 'warped'))):
        c = Build(f'tower{v}')
        c.box(0, 0, 0, n - 1, 40, n - 1, 'air')
        for y in range(0, 35):
            c.disc(m, y, m, 6.3 if y < 5 or y > 32 else 5.3, wall if y != 33 else 'polished_blackstone_bricks', hollow=y > 4 and y != 33)
        for y in (4, 12, 20, 28):
            c.disc(m, y, m, 4.4, f'{wood}_planks')
        for y in range(5, 34):  # out on the roof
            c.set(m, y, m - 4, 'ladder[facing=south,waterlogged=false]')
        c.set(m, 32, m, light + HANG)
        for y in (10, 18, 26, 33):
            if y < 33:
                c.set(m, y + 1, m, light + HANG)
            for dx, dz in ((5, 0), (-5, 0)):
                c.box(m + dx, y - 3, m + dz, m + dx, y - 2, m + dz, 'iron_bars')
        for a in range(16):
            x, z = m + round(math.cos(a * math.pi / 8) * 6), m + round(math.sin(a * math.pi / 8) * 6)
            if a % 2:
                c.set(x, 35, z, c.pick(wall))
        # the door, in a frame, with a lamp under its little roof
        c.box(m - 1, 5, n - 3, m + 1, 7, n - 3, f'stripped_{wood}_stem[axis=y]')
        c.box(m, 5, n - 3, m, 6, n - 1, 'air')
        c.box(m - 1, 8, n - 2, m + 1, 8, n - 2, stairs(wood, 'north'))
        c.set(m, 7, n - 2, light + HANG)
        c.set(m - 2, 5, m, 'crafting_table')
        c.set(m + 3, 5, m, 'furnace[facing=west,lit=false]', {'id': 'minecraft:furnace'})
        c.set(m + 2, 13, m, 'cartography_table')
        c.chest(m - 3, 13, m, 'tower', 'east')
        c.box(m - 2, 21, m + 1, m - 2, 22, m + 1, 'bookshelf')
        c.set(m + 2, 21, m + 1, 'white_bed[facing=north,occupied=false,part=foot]')
        c.set(m + 2, 21, m, 'white_bed[facing=north,occupied=false,part=head]')
        c.chest(m, 21, m + 3, 'tower', 'north')
        # the reason somebody lived here
        c.set(m, 29, m + 2, 'dried_ghast[facing=north,hydration=0,waterlogged=false]')
        c.set(m + 2, 29, m, 'lectern[facing=west,has_book=false,powered=false]', {'id': 'minecraft:lectern'})
        c.chest(m - 2, 29, m + 2, 'tower_top', 'east')
        piece(c, f'tower/tower{v + 1}', 'tower')
    structure('wayfarers_tower', 'tower', ['nether_wastes', 'crimson_forest', 'warped_forest', 'charwood', 'ashfall', 'mushroom_vault', 'sulfur_fens', 'gilded_hollows'], 13, 5, 130477621, between(38, 52), adapt='beard_thin')


def small():
    # a hut on stilts over the fens
    c = Build('hut')
    c.box(0, 5, 0, 8, 12, 8, 'air')
    for x in (1, 7):
        for z in (1, 7):
            c.box(x, 0, z, x, 9, z, 'mangrove_log[axis=y]')
    c.box(0, 5, 0, 8, 5, 8, 'mangrove_planks')
    c.walls(1, 6, 1, 7, 8, 7, {'mud_bricks': 3, 'packed_mud': 2})
    for x in (1, 7):
        for z in (1, 7):
            c.box(x, 5, z, x, 8, z, 'mangrove_log[axis=y]')
    for k in range(4):
        c.box(k, 9 + k, 0, k, 9 + k, 8, stairs('mangrove', 'east'))
        c.box(8 - k, 9 + k, 0, 8 - k, 9 + k, 8, stairs('mangrove', 'west'))
        for x in range(k + 1, 8 - k):
            for z in (1, 7):
                c.set(x, 9 + k, z, 'mangrove_planks')
    c.box(4, 12, 0, 4, 12, 8, 'mangrove_planks')
    c.box(4, 13, 0, 4, 13, 8, slab('mangrove'))
    c.box(3, 5, 0, 5, 5, 0, 'air')
    c.box(3, 4, 0, 5, 4, 0, stairs('mangrove', 'south'))
    c.box(4, 6, 1, 4, 7, 1, 'air')
    c.set(4, 7, 7, 'glass_pane')
    c.set(2, 6, 6, 'cauldron')
    c.set(3, 6, 6, 'crafting_table')
    c.set(6, 6, 6, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'})
    c.box(4, 10, 4, 4, 11, 4, CHAIN)
    c.set(4, 9, 4, 'verdant_froglight[axis=y]')
    c.chest(6, 6, 2, 'hut', 'west')
    c.mob(4, 6, 4, 'witch')
    piece(c, 'hut/hut', 'hut')
    structure('fen_hut', 'hut', ['sulfur_fens'], 9, 3, 380216654, between(34, 60), adapt='beard_thin')

    # a piglin camp
    for v in range(3):
        c = Build(f'camp{v}')
        for x in range(17):
            for z in range(17):
                d = math.hypot(x - 8, z - 8)
                if d < 8.4:
                    c.box(x, 5, z, x, 11, z, 'air')
                    c.set(x, 4, z, c.pick({'blackstone': 4, 'netherrack': 5, 'crimson_nylium': 3}))
                    c.box(x, 1, z, x, 3, z, 'netherrack')
        c.set(8, 4, 8, 'netherrack')
        c.set(8, 5, 8, 'campfire[facing=north,lit=true,signal_fire=false,waterlogged=false]')
        for i in range(3):
            a = v * .7 + i * math.tau / 3
            x, z = round(8 + math.cos(a) * 5), round(8 + math.sin(a) * 5)
            col = c.r.choice(['red', 'orange', 'yellow', 'black'])
            for k in range(3):
                for q in range(-1, 2):
                    c.set(x - 2 + k, 5 + k, z + q, f'{col}_wool')
                    c.set(x + 2 - k, 5 + k, z + q, f'{col}_wool')
            c.box(x, 5, z - 1, x, 6, z + 1, 'air')
        c.set(8, 5, 2, 'gold_block')
        c.set(8, 6, 2, 'piglin_head[powered=false,rotation=8]', {'id': 'minecraft:skull'})
        c.chest(3, 5, 9, 'camp', 'east')
        for q in ((6, 7), (10, 9), (8, 11)):
            c.mob(q[0], 5, q[1], 'piglin', IsImmuneToZombification=Byte(1))
        piece(c, f'camp/camp{v + 1}', 'camp')
    structure('gold_camp', 'camp', ['crimson_forest', 'gilded_hollows', 'nether_wastes', 'quartz_steppe', 'red_dunes'], 10, 4, 827720166, between(36, 64), adapt='beard_thin')

    # a burnt waystation, half gone
    c = Build('ruin')
    for x in range(13):
        for z in range(13):
            edge = x in (0, 12) or z in (0, 12)
            c.box(x, 1, z, x, 4, z, CITADEL)
            c.box(x, 5, z, x, 11, z, 'air')
            if not edge and c.r.random() < .15:
                c.set(x, 4, z, c.r.choice(['magma_block', 'gravel', 'netherrack']))
    # What is left of the walls: broken down more in the middle than at the corners, and nothing in the air.
    tall = 6
    for x, z in [(x, 0) for x in range(13)] + [(12, z) for z in range(1, 13)] + [(x, 12) for x in range(11, -1, -1)] + [(0, z) for z in range(11, 0, -1)]:
        tall = 7 if x in (0, 12) and z in (0, 12) else max(2, min(6, tall + c.r.choice([-2, -1, -1, 0, 1, 1])))
        c.box(x, 5, z, x, 4 + tall, z, CITADEL)
    c.box(5, 5, 0, 7, 7, 0, 'air')
    c.chest(10, 5, 10, 'ruin', 'west')
    c.set(3, 5, 9, 'soul_campfire[facing=north,lit=true,signal_fire=false,waterlogged=false]')
    c.set(6, 5, 6, 'chiseled_polished_blackstone')
    c.spawner(6, 5, 9, 'wither_skeleton', 'skeleton')
    piece(c, 'ruin/ruin', 'ruin')
    structure('charred_ruin', 'ruin', ['charwood', 'ashfall', 'nether_wastes', 'soul_sand_valley', 'basalt_deltas'], 9, 3, 556102988, between(36, 60), adapt='beard_thin')

    # a pagoda that hangs with the gardens
    c = Build('shrine')
    c.box(0, 0, 0, 12, 11, 12, 'air')
    c.box(1, 1, 1, 11, 1, 11, 'warped_planks')
    for x in (1, 11):
        for z in (1, 11):
            c.box(x, 1, z, x, 30, z, CHAIN)
            c.box(x, 1, z, x, 7, z, 'stripped_warped_stem[axis=y]')
    c.walls(1, 2, 1, 11, 2, 11, 'warped_fence')
    for x in (1, 11):
        for z in (1, 11):
            c.set(x, 2, z, 'stripped_warped_stem[axis=y]')
    c.box(5, 2, 1, 7, 2, 1, 'air')
    c.set(6, 14, 6, 'lightning_rod[facing=up,powered=false,waterlogged=false]')
    for k in range(6):
        c.box(k, 8 + k, k, 12 - k, 8 + k, 12 - k, 'crimson_planks' if k % 2 else 'warped_planks')
    c.box(6, 0, 6, 6, 0, 6, 'verdant_froglight[axis=y]')
    c.box(5, 2, 5, 7, 2, 7, 'moss_block')
    c.set(6, 3, 6, 'verdant_froglight[axis=y]')
    c.set(6, 7, 6, 'lantern' + HANG)
    c.chest(6, 2, 10, 'shrine', 'north')
    c.mob(6, 4, 4, 'cave_spider')
    piece(c, 'shrine/shrine', 'shrine')
    structure('hanging_shrine', 'shrine', ['hanging_gardens'], 10, 4, 607733120, between(78, 86), adapt='none')


# ================================================================ Lanternhold
def villager(c, x, y, z, name, work, look, tag=None, offers=()):
    """Somebody who lives here. A master of their trade, so that no level brings them other offers."""
    data = {'CustomName': name, 'VillagerData': {'type': mc(look), 'profession': mc(work), 'level': 5}, 'Xp': 250}
    if offers:
        stack = lambda s: {'id': mc(s[0]), 'count': s[1]}
        data['Offers'] = {'Recipes': [{'buy': stack(a), 'sell': stack(b), 'maxUses': 1000000, 'uses': 0, 'xp': 0, 'rewardExp': Byte(1), 'priceMultiplier': 0.0} for a, b in offers]}
    c.mob(x, y, z, 'villager', **data, **({'tags': [tag]} if tag else {}))


def lanternhold():
    """A round vault that keeps the Nether out, and a small town under it."""
    m, R = 23, 22
    c = Build('lanternhold')
    far = lambda x, z: max(abs(x - m), abs(z - m), (abs(x - m) + abs(z - m)) / 1.5)
    vault = lambda t, r, y: y + 11 * math.sqrt(max(0, 1 - (t / r) ** 2))
    rib = lambda x, z: x == m or z == m or abs(x - m) == abs(z - m)
    ceiling = {}
    for x in range(47):
        for z in range(47):
            t = far(x, z)
            if t > R:
                continue
            for y in range(0, 28):
                if y <= vault(t, R, 14):
                    inside = t <= R - 2 and y > 4 and y <= vault(t, R - 2, 12)
                    lining = t <= R - 1 and y > 4 and y <= vault(t, R - 1, 13)
                    c.set(x, y, z, 'air' if inside else 'polished_basalt[axis=y]' if rib(x, z) else c.pick({'mud_bricks': 6, 'packed_mud': 3, 'bricks': 2} if lining else {'polished_blackstone_bricks': 7, 'blackstone': 3, 'cracked_polished_blackstone_bricks': 2}))
                    if inside:
                        ceiling[x, z] = y
            if t <= R - 2:
                c.set(x, 4, z, c.pick({'polished_tuff': 6, 'tuff_bricks': 5, 'packed_mud': 2} if t > 9 else {'mud_bricks': 6, 'bricks': 2, 'packed_mud': 2}))
    # From outside, lights in the wall and one on top say that somebody lives here.
    for x in range(47):
        for z in range(47):
            if R - 1 < far(x, z) <= R and (x * 2 + z) % 9 == 0 and abs(x - m) > 3 and abs(z - m) > 3:
                c.set(x, 10, z, 'ochre_froglight[axis=y]')
                c.set(x, 9, z, 'chiseled_polished_blackstone')
                c.set(x, 11, z, 'chiseled_polished_blackstone')
    c.box(m - 1, 25, m - 1, m + 1, 25, m + 1, 'shroomlight')
    c.box(m - 1, 26, m - 1, m + 1, 26, m + 1, 'polished_blackstone_brick_wall')
    c.box(m, 26, m, m, 27, m, 'shroomlight')
    # The open floor in the middle: a lantern laid in stone. Nothing stands within six blocks.
    for x in range(m - 6, m + 7):
        for z in range(m - 6, m + 7):
            d = round(math.hypot(x - m, z - m))
            if d <= 6:
                c.set(x, 4, z, {0: 'shroomlight', 1: 'resin_bricks', 2: 'resin_bricks', 3: 'polished_blackstone', 4: 'mud_bricks', 5: 'mud_bricks', 6: 'polished_blackstone'}[d])
    for z in list(range(1, m - 6)) + list(range(m + 7, 46)):
        c.box(m - 1, 4, z, m + 1, 4, z, 'polished_blackstone_bricks')
    # Two gates. Players open them; nothing that hunts here can.
    for z, out in ((2, -1), (44, 1)):
        c.box(m - 1, 5, z - 1, m + 1, 7, z + 1, 'air')
        for x in (m - 2, m + 2):
            c.box(x, 5, z - 1, x, 8, z + 1, 'polished_basalt[axis=y]')
        c.box(m - 2, 8, z - 1, m + 2, 8, z + 1, 'chiseled_polished_blackstone')
        c.box(m - 1, 7, z, m + 1, 7, z, 'iron_bars')
        for x in (m - 1, m, m + 1):
            c.set(x, 5, z, f'crimson_fence_gate[facing={"south" if out > 0 else "north"},in_wall=false,open=false,powered=false]')
        edge = z + 2 * out
        c.box(m - 2, 4, edge, m + 2, 4, edge, 'polished_blackstone_bricks')
        c.box(m - 2, 5, edge, m + 2, 9, edge, 'air')
        for x in (m - 2, m + 2):
            c.set(x, 5, edge, 'polished_blackstone_brick_wall')
            c.set(x, 6, edge, 'lantern[hanging=false,waterlogged=false]')
    # The hall, open to the square.
    x0, x1, z0, z1 = 15, 31, 4, 13
    c.box(x0, 4, z0, x1, 4, z1, 'crimson_planks')
    c.walls(x0, 5, z0, x1, 10, z1, {'mud_bricks': 6, 'packed_mud': 2})
    for x in (x0, 19, 27, x1):
        for z in (z0, z1):
            c.box(x, 5, z, x, 10, z, 'stripped_crimson_stem[axis=y]')
    c.box(20, 5, z1, 26, 8, z1, 'air')
    c.box(m - 1, 5, z0, m + 1, 7, z0, 'air')
    c.box(x0, 11, z0, x1, 11, z1, 'crimson_planks')
    for x in range(x0, x1 + 1):
        c.set(x, 12, z0, slab('crimson'))
        c.set(x, 12, z1, slab('crimson'))
    for side, x in (('west', 17), ('east', 29)):
        c.box(x, 5, 7, x, 5, 11, slab('crimson', 'top'))
        for z in range(7, 12):
            for dx, f in ((-1, 'west'), (1, 'east')):
                c.set(x + dx, 5, z, stairs('warped', f))
        for z in (8, 10):
            c.set(x, 6, z, 'candle[candles=3,lit=true,waterlogged=false]')
        for z in (7, 11):
            c.set(x, 10, z, 'lantern' + HANG)
    c.box(16, 5, 5, 17, 7, 5, 'bookshelf')
    c.set(18, 5, 5, 'lectern[facing=south,has_book=false,powered=false]', {'id': 'minecraft:lectern'})
    c.set(30, 5, 5, 'smoker[facing=south,lit=true]', {'id': 'minecraft:smoker'})
    c.set(29, 5, 5, 'campfire[facing=south,lit=true,signal_fire=false,waterlogged=false]')
    c.chest(28, 5, 5, 'pantry', kind='barrel')
    c.set(20, 5, 12, 'respawn_anchor[charges=4]')
    c.set(26, 5, 12, 'chiseled_polished_blackstone')
    c.set(26, 6, 12, 'lantern[hanging=false,waterlogged=false]')
    c.box(m - 1, 4, z0, m + 1, 4, z1, 'red_nether_bricks')
    villager(c, 27, 5, 6, 'Bram the Cook', 'butcher', 'savanna', offers=[(('porkchop', 6), ('emerald', 1)), (('emerald', 1), ('cooked_porkchop', 5)), (('emerald', 1), ('golden_carrot', 3)), (('nether_wart', 16), ('emerald', 1)), (('emerald', 3), ('golden_apple', 1))])

    # The homes, each with its door to the square.
    def home(cx, cz, wood, face, inside):
        log = f'stripped_{wood}_stem[axis=y]'
        c.box(cx - 3, 4, cz - 3, cx + 3, 4, cz + 3, f'{wood}_planks')
        c.walls(cx - 3, 5, cz - 3, cx + 3, 8, cz + 3, {'mud_bricks': 5, 'packed_mud': 3})
        for x in (cx - 3, cx + 3):
            for z in (cz - 3, cz + 3):
                c.box(x, 5, z, x, 8, z, log)
        for x in (cx - 3, cx + 3):
            c.box(x, 6, cz, x, 7, cz, 'orange_stained_glass_pane')
        for k in range(3):
            for x in range(cx - 3, cx + 4):
                c.set(x, 9 + k, cz - 3 + k, stairs(wood, 'south'))
                c.set(x, 9 + k, cz + 3 - k, stairs(wood, 'north'))
            for x in (cx - 3, cx + 3):
                c.box(x, 9 + k, cz - 2 + k, x, 9 + k, cz + 2 - k, f'{wood}_planks')
        c.box(cx - 3, 12, cz, cx + 3, 12, cz, slab(wood))
        z = cz + (3 if face == 'south' else -3)
        for y, half in ((5, 'lower'), (6, 'upper')):
            c.set(cx, y, z, f'{wood}_door[facing={BACK[face]},half={half},hinge=left,open=false,powered=false]')
        c.set(cx, 8, cz, 'lantern' + HANG)
        c.set(cx, 9, cz, CHAIN)
        c.box(cx, 10, cz, cx, 11, cz, CHAIN)
        inside(cx, cz)

    def weaver(x, z):
        c.box(x - 1, 5, z - 1, x + 1, 5, z + 1, 'orange_carpet')
        c.set(x - 2, 5, z - 2, 'loom[facing=south]')
        c.box(x + 2, 5, z - 2, x + 2, 6, z - 2, 'red_wool')
        c.set(x + 2, 5, z + 1, slab('warped', 'top'))
        c.chest(x - 2, 5, z + 2, 'lanternhold', kind='barrel')

    def keeper(x, z):
        c.box(x - 2, 5, z - 2, x + 2, 6, z - 2, 'bookshelf')
        c.set(x, 5, z - 2, 'chiseled_bookshelf[facing=south,slot_0_occupied=false,slot_1_occupied=false,slot_2_occupied=false,slot_3_occupied=false,slot_4_occupied=false,slot_5_occupied=false]', {'id': 'minecraft:chiseled_bookshelf'})
        c.set(x + 2, 5, z + 1, 'cartography_table')
        c.box(x - 1, 5, z, x + 1, 5, z + 1, 'cyan_carpet')

    def brewer(x, z):
        c.set(x - 2, 5, z + 2, 'brewing_stand[has_bottle_0=false,has_bottle_1=false,has_bottle_2=false]', {'id': 'minecraft:brewing_stand'})
        c.set(x - 1, 5, z + 2, 'water_cauldron[level=3]')
        c.chest(x + 2, 5, z + 2, 'pantry', kind='barrel')
        c.box(x, 5, z, x + 1, 5, z + 1, 'purple_carpet')

    def family(x, z):
        c.set(x + 2, 5, z + 2, 'crafting_table')
        c.set(x + 1, 5, z + 2, 'furnace[facing=north,lit=false]', {'id': 'minecraft:furnace'})
        c.box(x - 2, 5, z + 1, x - 2, 5, z + 2, slab('crimson', 'top'))
        c.set(x - 2, 6, z + 2, 'potted_crimson_fungus')
        c.box(x - 1, 5, z - 1, x + 1, 5, z, 'red_carpet')
        c.chest(x - 2, 5, z - 2, 'lanternhold', kind='barrel')
    home(11, 11, 'warped', 'south', weaver)
    home(35, 11, 'crimson', 'south', keeper)
    home(11, 35, 'crimson', 'north', brewer)
    home(35, 35, 'warped', 'north', family)
    # The forge: a roof on posts, and fire under it.
    c.box(4, 4, 18, 11, 4, 28, {'polished_blackstone': 3, 'blackstone': 2})
    for x in (4, 11):
        for z in (18, 28):
            c.box(x, 5, z, x, 8, z, 'polished_blackstone_brick_wall')
    c.box(4, 9, 18, 11, 9, 28, slab('cut_copper'))
    c.box(5, 9, 21, 7, 9, 25, 'air')
    c.box(4, 5, 21, 4, 8, 25, 'bricks')
    for z in (21, 25):
        c.box(4, 5, z, 6, 8, z, 'bricks')
    c.box(4, 9, 21, 7, 9, 25, 'bricks')
    c.box(5, 10, 22, 6, 13, 24, 'bricks')
    c.box(5, 4, 22, 5, 4, 24, 'magma_block')
    c.set(5, 5, 23, 'lava_cauldron')
    for z in (22, 24):
        c.set(5, 5, z, 'blast_furnace[facing=east,lit=true]', {'id': 'minecraft:blast_furnace'})
    c.set(9, 5, 21, 'anvil[facing=west]')
    c.set(9, 5, 25, 'smithing_table')
    c.set(5, 5, 19, 'grindstone[face=floor,facing=east]')
    c.chest(5, 5, 27, 'lanternhold_forge', kind='barrel')
    for z in (19, 27):
        c.set(9, 8, z, 'lantern' + HANG)
        c.set(9, 9, z, 'waxed_cut_copper')
    villager(c, 8, 5, 23, 'Oda the Smith', 'weaponsmith', 'desert', 'emberdeep_smith', [(('gold_ingot', 6), ('emerald', 1)), (('coal', 16), ('emerald', 1)), (('emerald', 4), ('iron_pickaxe', 1)), (('emerald', 2), ('fire_charge', 6))])
    # The market corner: three stalls under striped cloth.
    for z, colour, goods in ((18, 'orange', 'shroomlight'), (22, 'yellow', 'melon'), (26, 'red', 'nether_wart_block')):
        for x in (37, 41):
            for q in (z, z + 2):
                c.box(x, 5, q, x, 7, q, 'crimson_fence')
        for x in range(37, 42):
            for q in range(z, z + 3):
                c.set(x, 8, q, f'{colour}_wool' if x % 2 else 'white_wool')
        c.box(37, 5, z + 1, 37, 5, z + 1, slab('crimson', 'top'))
        c.set(38, 5, z, 'barrel[facing=up,open=false]', {'id': 'minecraft:barrel'})
        c.set(41, 5, z + 1, goods)
        c.set(41, 6, z + 1, 'lantern[hanging=false,waterlogged=false]')
    villager(c, 39, 5, 19, 'Sefa the Lampwright', 'cleric', 'jungle', offers=[(('glowstone_dust', 12), ('emerald', 1)), (('emerald', 1), ('lantern', 4)), (('emerald', 1), ('soul_lantern', 4)), (('emerald', 2), ('shroomlight', 3)), (('emerald', 5), ('ender_pearl', 1))])
    villager(c, 39, 5, 27, 'Tamsin the Wayfarer', 'cartographer', 'savanna', 'emberdeep_wayfarer', [(('leather', 6), ('emerald', 1)), (('emerald', 2), ('compass', 1)), (('emerald', 4), ('obsidian', 4)), (('emerald', 6), ('saddle', 1))])
    # A garden and a pen on either side of the street.
    c.box(16, 4, 33, 20, 4, 38, 'soul_sand')
    for x in range(16, 21):
        for z in range(33, 39):
            c.set(x, 5, z, f'nether_wart[age={c.r.randint(1, 3)}]' if x != 18 else 'air')
    c.box(18, 4, 33, 18, 4, 38, 'polished_tuff')
    c.box(27, 4, 33, 30, 4, 38, 'moss_block')
    c.walls(26, 5, 32, 31, 5, 39, 'crimson_fence')
    c.set(26, 5, 35, 'crimson_fence_gate[facing=west,in_wall=false,open=false,powered=false]')
    for x, z in ((28, 34), (29, 36), (28, 37)):
        c.mob(x, 5, z, 'chicken')
    villager(c, m + 5, 5, m + 9, 'Exile', 'none', 'desert')
    villager(c, m - 6, 5, m - 7, 'Exile', 'none', 'savanna')
    for z in (15, 40):
        c.mob(m + (3 if z < 20 else -1), 5, z, 'iron_golem', PlayerCreated=Byte(1), CustomName='Lantern Warden')
    # And the lanterns: the town's sky.
    for x in range(5, 43, 4):
        for z in range(5, 43, 4):
            x1, z1 = x + c.r.randint(-1, 1), z + c.r.randint(-1, 1)
            top = ceiling.get((x1, z1))
            if top is None or math.hypot(x1 - m, z1 - m) < 5:
                continue
            under = max(y for y in range(4, top + 1) if y == 4 or c.get(x1, y, z1) != 'air')
            low = max(under + 4, 10)
            if low >= top:
                continue
            y = c.r.randint(low, min(top - 1, low + 6))
            c.box(x1, y + 1, z1, x1, top, z1, CHAIN)
            c.set(x1, y, z1, c.r.choice(['lantern'] * 5 + ['soul_lantern']) + HANG)
    top = ceiling[m, m]
    c.box(m, 17, m, m, top, m, CHAIN)
    c.box(m - 2, 16, m, m + 2, 16, m, 'crimson_fence')
    c.box(m, 16, m - 2, m, 16, m + 2, 'crimson_fence')
    for dx, dz in ((-2, 0), (2, 0), (0, -2), (0, 2), (0, 0)):
        c.set(m + dx, 15, m + dz, 'lantern' + HANG)
    piece(c, 'lanternhold/hold', 'lanternhold')
    calm = {kind: {'bounding_box': 'full', 'spawns': []} for kind in ('monster', 'creature', 'ambient', 'misc')}
    structure('lanternhold', 'lanternhold', [*VANILLA, *NEW], 19, 8, 913540277, between(38, 52), adapt='beard_box', spawns=calm)


# ================================================================ places on the old road
def hushed_shrine():
    """A camp the frost took in its sleep. Its people are ice, and somebody still keeps the lamp."""
    n, m = 27, 13
    c = Build('hushed')
    pale = {'snow_block': 6, 'packed_ice': 3, 'soul_soil': 2, 'calcite': 1}
    for x in range(n):
        for z in range(n):
            d = math.hypot(x - m, z - m) + c.r.random() * .8
            if d < 13:
                c.box(x, 1 if d < 11 else 2, z, x, 3, z, {'packed_ice': 3, 'soul_soil': 2})
                c.set(x, 4, z, c.pick(pale))
                c.box(x, 5, z, x, 12 - int(d / 3), z, 'air')
                if 4 < d < 12 and c.r.random() < .3:
                    c.set(x, 5, z, f'snow[layers={c.r.randint(1, 3)}]')
    # teeth of ice that grew inwards round the camp
    for i in range(15):
        a = i * math.tau / 15 + c.r.random() * .2
        if abs(math.sin(a / 2)) < .15:
            continue
        x, z, h = m + math.cos(a) * 12, m + math.sin(a) * 12, c.r.randint(3, 8)
        lean = lambda y: (round(x - math.cos(a) * (y - 4) * .35), round(z - math.sin(a) * (y - 4) * .35))
        for y in range(4, 5 + h):  # each block stands on the one below, or beside it
            (x0, z0), (x1, z1) = lean(max(4, y - 1)), lean(y)
            for q in ((x0, z0), (x1, z0), (x1, z1)):
                c.set(q[0], y, q[1], c.pick({'packed_ice': 4, 'blue_ice': 1}))
    # the shrine
    for k in range(2):
        c.box(m - 4 + k, 5 + k, m - 4 + k, m + 4 - k, 5 + k, m + 4 - k, {'calcite': 3, 'smooth_quartz': 2})
        for t in range(-4 + k, 5 - k):
            c.set(m + t, 5 + k, m - 4 + k, stairs('quartz', 'south'))
            c.set(m + t, 5 + k, m + 4 - k, stairs('quartz', 'north'))
            c.set(m - 4 + k, 5 + k, m + t, stairs('quartz', 'east'))
            c.set(m + 4 - k, 5 + k, m + t, stairs('quartz', 'west'))
    for i, (x, z) in enumerate(((m - 2, m - 2), (m + 2, m - 2), (m + 2, m + 2), (m - 2, m + 2))):
        h = (12, 12, 9, 12)[i]
        c.box(x, 7, z, x, h, z, 'quartz_pillar[axis=y]')
    c.box(m - 2, 13, m - 2, m + 2, 13, m - 2, 'chiseled_quartz_block')
    c.box(m - 2, 13, m - 1, m - 2, 13, m + 2, 'chiseled_quartz_block')
    c.set(m, 12, m - 2, 'soul_lantern' + HANG)
    c.set(m - 2, 12, m, 'soul_lantern' + HANG)
    key = {'minecraft:custom_name': 'Hushed Key', 'minecraft:lore': ['It makes no sound when it falls.']}
    hushed = lambda kind, head: {'id': mc(kind), 'CustomName': 'Hushed One', 'Silent': Byte(1), 'equipment': {'head': {'id': mc(head), 'count': 1}}, 'drop_chances': {'head': 0.0}}
    config = {'simultaneous_mobs': 3.0, 'simultaneous_mobs_added_per_player': 1.0, 'total_mobs': 8.0, 'total_mobs_added_per_player': 3.0, 'ticks_between_spawn': 30, 'spawn_range': 5,
              'spawn_potentials': [{'data': {'entity': hushed('stray', 'packed_ice')}, 'weight': 3}, {'data': {'entity': hushed('wither_skeleton', 'packed_ice')}, 'weight': 1}],
              'loot_tables_to_eject': [{'data': f'{NS}:spawners/hushed_key', 'weight': 1}]}
    c.set(m, 7, m, 'trial_spawner[ominous=false,trial_spawner_state=inactive]', {'id': 'minecraft:trial_spawner', 'normal_config': config, 'ominous_config': config, 'required_player_range': 12, 'target_cooldown_length': 36000})
    c.set(m, 7, m - 2, 'vault[facing=south,ominous=false,vault_state=inactive]', {'id': 'minecraft:vault', 'config': {'loot_table': f'{NS}:chests/hushed_shrine', 'key_item': {'id': 'minecraft:trial_key', 'count': 1, 'components': key}, 'activation_range': 4.0, 'deactivation_range': 4.5}})
    put(f'{NS}/loot_table/spawners/hushed_key', {'type': 'minecraft:chest', 'pools': [{'rolls': 1, 'entries': [{'type': 'minecraft:item', 'name': 'minecraft:trial_key', 'modifier': {'type': 'minecraft:set_components', 'components': key}}]}]})
    # the camp: tents, a fire that went out, and those who sat at it
    for x, z in ((4, 9), (21, 7), (6, 20)):
        for k in range(3):
            for q in range(-1, 2):
                c.set(x - 2 + k, 5 + k, z + q, 'white_wool')
                c.set(x + 2 - k, 5 + k, z + q, 'white_wool' if (k, q) != (1, 0) else 'light_gray_wool')
        c.box(x, 5, z - 1, x, 6, z + 1, 'air')
    c.set(19, 5, 19, 'soul_campfire[facing=north,lit=false,signal_fire=false,waterlogged=false]')
    for i, (x, z) in enumerate(((17, 20), (19, 22), (21, 20), (20, 17), (9, 23), (14, 21), (8, 6), (23, 12))):
        c.set(x, 5, z, 'packed_ice')
        c.set(x, 6, z, 'ice' if i % 3 else 'packed_ice')
        c.set(x, 7, z, f'skeleton_skull[powered=false,rotation={(i * 5) % 16}]', {'id': 'minecraft:skull'})
    c.chest(21, 5, 8, 'hushed_camp', 'south')
    c.chest(6, 5, 21, 'hushed_camp', 'south')
    piece(c, 'hushed/shrine', 'hushed')
    structure('hushed_shrine', 'hushed', ['soulfrost', 'soul_sand_valley', 'warped_forest', 'weeping_spires', 'quartz_steppe', 'nether_wastes'], 12, 5, 264019583, between(36, 58), adapt='beard_thin')


def lost_caravan():
    """Two wagons on an old road. One wayfarer lived, in a cage, with the raiders at the fire."""
    l, w = 37, 17
    m = w // 2
    c = Build('caravan')
    for x in range(l):
        for z in range(w):
            edge = abs(z - m) + c.r.random() * 1.5 + max(0, 3 - x, x - l + 4) * .8
            if edge < 9:
                c.box(x, 1, z, x, 3, z, {'blackstone': 3, 'netherrack': 4})
                c.set(x, 4, z, c.pick({'polished_blackstone_bricks': 4, 'cracked_polished_blackstone_bricks': 4, 'gravel': 3, 'blackstone': 2} if abs(z - m) <= 2 else {'netherrack': 5, 'blackstone': 3, 'gravel': 1}))
                c.box(x, 5, z, x, 12 - int(max(0, edge - 4)), z, 'air')
    # way marks of the Wayfarers, one still lit
    for x, lit in ((4, False), (18, True), (32, False)):
        c.box(x, 5, m - 4, x, 7, m - 4, 'polished_blackstone_brick_wall')
        c.set(x, 8, m - 4, 'chiseled_polished_blackstone')
        c.set(x, 9, m - 4, 'lantern[hanging=false,waterlogged=false]' if lit else 'polished_blackstone_button[face=floor,facing=north,powered=false]')

    def wagon(x, cloth, broken):
        c.box(x, 6, m - 1, x + 6, 6, m + 1, 'dark_oak_planks')
        for q in (x + 1, x + 5):
            for z in (m - 2, m + 2):
                if not (broken and q == x + 5 and z > m):
                    c.box(q, 5, z, q, 6, z, 'dark_oak_log[axis=z]')
        for q in range(x, x + 7):
            for z in (m - 1, m + 1):
                c.set(q, 7, z, 'dark_oak_fence')
            if not broken or q < x + 4:
                for z, y in ((m - 1, 8), (m, 9), (m + 1, 8)):
                    if not broken or c.r.random() < .85:
                        c.set(q, y, z, f'{cloth}_wool' if q % 3 else 'white_wool')
        c.box(x + 7, 6, m, x + 8, 6, m, 'dark_oak_fence')
    wagon(4, 'cyan', False)
    c.chest(5, 7, m, 'lost_caravan', kind='barrel')
    c.chest(9, 7, m, 'lost_caravan', kind='barrel')
    wagon(14, 'light_blue', True)
    c.chest(15, 7, m, 'lost_caravan', kind='barrel')
    for x, z in ((21, m + 2), (20, m + 4), (12, m + 4)):
        c.set(x, 5, z, 'barrel[facing=east,open=true]', {'id': 'minecraft:barrel'})
    c.set(20, 5, m + 3, 'dark_oak_log[axis=x]')
    # what pulled them
    for x in (24, 25, 26):
        c.set(x, 5, m, 'bone_block[axis=x]')
        for z in (m - 1, m + 1):
            c.box(x, 5, z, x, 6, z, 'bone_block[axis=y]') if x != 25 else None
    c.set(27, 5, m, 'skeleton_skull[powered=false,rotation=4]', {'id': 'minecraft:skull'})
    # the cage and the fire
    c.box(27, 5, m + 3, 31, 5, m + 7, 'air')
    c.box(27, 4, m + 3, 31, 4, m + 7, 'polished_blackstone')
    c.walls(28, 5, m + 4, 30, 6, m + 6, 'iron_bars')
    c.box(28, 7, m + 4, 30, 7, m + 6, slab('polished_blackstone'))
    c.set(29, 5, m + 4, 'crimson_fence_gate[facing=north,in_wall=false,open=false,powered=false]')
    c.set(29, 6, m + 4, 'crimson_fence')
    villager(c, 29, 5, m + 5, 'Ivo the Wayfarer', 'cartographer', 'savanna', 'emberdeep_wayfarer', [(('leather', 6), ('emerald', 1)), (('emerald', 2), ('compass', 1)), (('emerald', 4), ('obsidian', 4)), (('emerald', 6), ('saddle', 1))])
    c.set(24, 4, m + 5, 'netherrack')
    c.set(24, 5, m + 5, 'campfire[facing=north,lit=true,signal_fire=false,waterlogged=false]')
    for x, z, kind in ((22, m + 5, 'piglin'), (24, m + 3, 'piglin'), (25, m + 6, 'piglin'), (27, m + 2, 'piglin_brute')):
        c.mob(x, 5, z, kind, IsImmuneToZombification=Byte(1), CustomName='Road Raider', tags=['emberdeep_guard'])
    for i in range(8):
        x, z = c.r.randint(2, l - 4), m + c.r.randint(-2, 2)
        c.set(x, 4, z, 'suspicious_gravel[dusted=0]', {'id': 'minecraft:brushable_block', 'LootTable': f'{NS}:archaeology/lost_caravan'})
    piece(c, 'caravan/caravan', 'caravan')
    structure('lost_caravan', 'caravan', ['nether_wastes', 'crimson_forest', 'warped_forest', 'basalt_deltas', 'ashfall', 'charwood', 'red_dunes', 'gilded_hollows', 'sulfur_fens', 'mushroom_vault'], 11, 4, 708812346, between(36, 58), adapt='beard_thin')


# ================================================================ loot
def loot():
    def n(a, b): return a if a == b else {'type': 'minecraft:uniform', 'min': a, 'max': b}

    def item(i, w=1, a=1, b=1, ench=None, worn=False):
        m = []
        if b > 1:
            m.append({'type': 'minecraft:set_count', 'count': n(a, b)})
        if worn:
            m.append({'type': 'minecraft:set_damage', 'damage': {'type': 'minecraft:uniform', 'min': .4, 'max': .95}})
        if ench:
            m.append({'type': 'minecraft:enchant_with_levels', 'levels': n(*ench), 'options': '#minecraft:on_random_loot'})
        e = {'type': 'minecraft:item', 'name': mc(i), 'weight': w}
        if m:
            e['modifier'] = m[0] if len(m) == 1 else m
        return e

    def book(w, *levels):
        return {'type': 'minecraft:item', 'name': 'minecraft:book', 'weight': w, 'modifier': {'type': 'minecraft:enchant_with_levels', 'levels': n(*levels), 'options': '#minecraft:on_random_loot'}}

    def table(name, *pools, kind='chest'):
        put(f'{NS}/loot_table/{name}', {'type': 'minecraft:' + kind, 'pools': [{'rolls': n(*r), 'entries': e} for r, e in pools]})
    basic = [item('gold_ingot', 12, 2, 7), item('gold_nugget', 10, 4, 18), item('iron_ingot', 10, 2, 6), item('quartz', 9, 4, 12), item('blaze_powder', 6, 1, 4), item('magma_cream', 6, 1, 4), item('glowstone_dust', 8, 3, 9),
             item('obsidian', 6, 2, 6), item('string', 6, 2, 6), item('arrow', 8, 6, 20), item('golden_carrot', 5, 1, 4)]
    fine = [item('diamond', 8, 1, 3), item('netherite_scrap', 3), item('golden_apple', 6), item('ender_pearl', 6, 1, 3), item('saddle', 4), item('crying_obsidian', 6, 1, 5)]
    arms = [item(f'{m}_{k}', 3 if m == 'diamond' else 5, ench=(12, 28), worn=m == 'diamond') for m in ('golden', 'iron', 'diamond') for k in ('sword', 'axe', 'pickaxe', 'helmet', 'chestplate', 'leggings', 'boots')]
    food = [item('cooked_porkchop', 10, 2, 6), item('golden_carrot', 6, 1, 5), item('mushroom_stew', 5), item('bread', 8, 2, 5), item('nether_wart', 8, 2, 8), item('sugar', 6, 2, 6), item('crimson_fungus', 6, 1, 4), item('honey_bottle', 3)]
    table('chests/citadel', ((3, 6), basic), ((0, 2), fine))
    table('chests/citadel_arms', ((2, 3), arms), ((2, 4), basic))
    table('chests/citadel_books', ((2, 4), [book(6, 15, 30), item('book', 6, 1, 4), item('paper', 6, 2, 8), item('experience_bottle', 5, 1, 4)]), ((1, 2), fine))
    table('chests/citadel_treasure', ((3, 5), [item('gold_block', 8, 1, 4), item('ancient_debris', 5, 1, 2), item('diamond', 8, 2, 5), item('netherite_ingot', 1), item('enchanted_golden_apple', 1), item('netherite_upgrade_smithing_template', 2)]), ((1, 2), arms), ((2, 4), basic))
    table('chests/pantry', ((3, 6), food), ((0, 2), basic))
    pale = [item('bone', 12, 2, 8), item('soul_sand', 6, 2, 8), item('amethyst_shard', 8, 2, 8), item('ghast_tear', 4, 1, 2), item('candle', 6, 1, 4), item('echo_shard', 1), item('quartz', 8, 3, 9), item('soul_lantern', 5, 1, 2)]
    table('chests/reliquary', ((3, 6), pale), ((0, 2), fine))
    table('chests/reliquary_books', ((2, 4), [book(8, 20, 34), item('book', 5, 1, 3), item('experience_bottle', 6, 2, 6)]), ((1, 3), pale))
    table('chests/reliquary_treasure', ((2, 4), [item('diamond', 8, 2, 5), item('emerald', 8, 4, 12), item('totem_of_undying', 2), item('ancient_debris', 4, 1, 2), item('enchanted_golden_apple', 1), book(5, 30, 39)]), ((2, 4), pale))
    metal = [item('raw_iron', 10, 3, 10), item('raw_copper', 12, 5, 16), item('iron_ingot', 10, 2, 8), item('copper_ingot', 10, 4, 14), item('coal', 8, 4, 14), item('redstone', 8, 4, 12), item('blaze_rod', 5, 1, 3), item('lightning_rod', 2), item('piston', 3, 1, 3), item('fire_charge', 6, 1, 5)]
    table('chests/foundry', ((3, 6), metal), ((0, 2), fine))
    table('chests/foundry_stores', ((2, 4), metal))
    table('chests/foundry_treasure', ((2, 4), [item('iron_block', 8, 1, 4), item('ancient_debris', 6, 1, 3), item('diamond', 7, 1, 4), item('netherite_upgrade_smithing_template', 2), item('heavy_core', 1)]), ((1, 2), arms), ((2, 4), metal))
    table('chests/observatory', ((2, 4), [item('amethyst_shard', 10, 3, 9), item('spyglass', 5), item('quartz', 10, 4, 16), item('ender_pearl', 7, 1, 4), item('ender_eye', 3, 1, 2), book(6, 18, 32), item('glow_ink_sac', 4, 1, 4)]), ((1, 2), fine))
    table('chests/barrow', ((3, 5), [item('bone', 10, 2, 8), item('rotten_flesh', 8, 2, 8), item('gold_ingot', 10, 2, 8), item('raw_gold', 8, 2, 6), item('golden_apple', 4), item('emerald', 6, 1, 5), item('red_sand', 5, 2, 8)]), ((0, 1), arms), ((0, 1), fine))
    table('archaeology/barrow', ((1, 1), [item('gold_nugget', 6), item('bone', 6), item('emerald', 3), item('gold_ingot', 3), item('raw_gold', 3), item('golden_apple', 1), item('diamond', 1)]), kind='archaeology')
    table('chests/tower', ((3, 6), [item('bread', 8, 1, 4), item('arrow', 8, 4, 16), item('leather', 6, 1, 4), item('map', 5), item('compass', 4), item('iron_ingot', 7, 1, 5), item('paper', 6, 1, 6), item('string', 6, 1, 5), item('snowball', 6, 3, 12), item('torch', 8, 4, 12)]), ((0, 1), arms))
    table('chests/tower_top', ((1, 1), [item('brown_harness'), item('orange_harness'), item('light_gray_harness'), item('red_harness')]), ((1, 1), [item('fire_charge', 3, 1, 3), item('ghast_tear', 4, 1, 3)]), ((2, 3), [item('snowball', 5, 8, 16), item('golden_apple', 2), item('ender_pearl', 3, 1, 2)]))
    table('chests/hut', ((3, 5), [item('slime_ball', 9, 2, 7), item('glass_bottle', 7, 1, 4), item('spider_eye', 6, 1, 4), item('fermented_spider_eye', 4, 1, 2), item('redstone', 6, 2, 6), item('sulfur', 6, 2, 8), item('nether_wart', 7, 2, 6), item('gunpowder', 6, 1, 5)]), ((0, 1), fine))
    table('chests/camp', ((2, 5), basic), ((1, 3), food), ((0, 1), arms))
    table('chests/ruin', ((2, 5), basic), ((0, 2), [item('charcoal', 6, 2, 8), item('wither_skeleton_skull', 1), item('bone', 6, 1, 5), item('flint_and_steel', 3), book(3, 10, 24)]))
    table('chests/shrine', ((3, 5), [item('glow_berries', 10, 3, 9), item('moss_block', 6, 2, 8), item('spore_blossom', 5, 1, 2), item('emerald', 6, 1, 6), item('honeycomb', 4, 1, 4), item('golden_carrot', 5, 1, 4)]), ((1, 2), fine))
    lamp = [item('lantern', 8, 1, 4), item('candle', 6, 1, 5), item('glowstone_dust', 8, 2, 8), item('string', 6, 1, 5), item('leather', 6, 1, 4), item('paper', 5, 1, 6), item('emerald', 4, 1, 3), item('orange_wool', 5, 1, 4)]
    table('chests/lanternhold', ((2, 4), lamp), ((1, 2), food))
    table('chests/lanternhold_forge', ((2, 4), metal))
    table('chests/hushed_camp', ((3, 5), [item('snowball', 8, 4, 12), item('bone', 7, 1, 5), item('leather', 6, 1, 4), item('soul_torch', 8, 4, 12), item('bread', 6, 1, 4), item('packed_ice', 6, 2, 6), item('emerald', 5, 1, 4), item('ghast_tear', 3)]), ((0, 1), arms))
    table('chests/hushed_shrine', ((1, 1), [item('diamond', 8, 3, 6), item('ancient_debris', 5, 1, 2), item('enchanted_golden_apple', 1), item('totem_of_undying', 2), book(6, 28, 38)]), ((1, 2), fine), ((2, 3), pale))
    table('chests/lost_caravan', ((3, 5), [item('leather', 7, 2, 6), item('compass', 4), item('map', 5), item('emerald', 8, 1, 6), item('iron_ingot', 8, 2, 7), item('white_wool', 6, 2, 6), item('saddle', 3), item('spyglass', 2), item('obsidian', 5, 2, 5), item('ender_pearl', 4, 1, 2)]), ((1, 2), food), ((0, 1), arms))
    table('archaeology/lost_caravan', ((1, 1), [item('gold_nugget', 6), item('iron_nugget', 6), item('compass', 2), item('emerald', 4), item('paper', 4), item('diamond', 1), item('golden_carrot', 3)]), kind='archaeology')


# Who gives way to whom, the strongest first, and how far in chunks each reaches from its spot.
# A building keeps off those before it that can stand in the same biome, so no two ever meet.
REACH = {'lanternhold': 3, 'cinder_citadel': 5, 'pale_reliquary': 5, 'ember_foundry': 5, 'glass_observatory': 2, 'hushed_shrine': 1, 'lost_caravan': 2, 'bone_barrow': 1, 'wayfarers_tower': 1, 'gold_camp': 1, 'charred_ruin': 1, 'hanging_shrine': 1, 'fen_hut': 1}


def zones(name):
    """What a building keeps off, the first of them for servers that know only the game's own single zone."""
    land = lambda n: set(json.loads(FILES[f'{NS}/worldgen/structure/{n}.json'])['biomes'])
    order = list(REACH)
    # No fortress's monsters come into Lanternhold. Fortresses reach further than anything of ours.
    game = [('minecraft:nether_complexes', 6 if name == 'lanternhold' else 4 + REACH[name])]
    own = [(f'{NS}:{o}', REACH[o] + REACH[name]) for o in order[:order.index(name)] if land(o) & land(name)]
    return [{'other_set': o, 'chunk_count': n} for o, n in own[:1] + game + own[1:]]


def build():
    citadel(); reliquary(); foundry(); observatory(); barrow(); tower(); small(); lanternhold(); hushed_shrine(); lost_caravan(); loot()
    for pool, elements in POOLS.items():
        put(f'{NS}/worldgen/template_pool/{pool}', {'fallback': f'{NS}:citadel/ends' if pool == 'citadel/ways2' else 'minecraft:empty', 'elements': elements})
    for name, spacing, separation, salt in SETS:
        first, *more = zones(name)
        put(f'{NS}/worldgen/structure_set/{name}', {
            'placement': {'type': 'minecraft:random_spread', 'spacing': spacing, 'separation': separation, 'salt': salt, 'exclusion_zone': first, 'flint:exclusion_zones': more},
            'structures': [{'structure': f'{NS}:{name}', 'weight': 1}]})
        # Without a display nobody sees it: it is how the plugin hears who comes to a building.
        put(f'{NS}/advancement/found/{name}', {'criteria': {'there': {'trigger': 'minecraft:location', 'conditions': {'player': {
            'type': 'minecraft:entity_properties', 'entity': 'this', 'predicate': {'minecraft:location': {'structures': f'{NS}:{name}'}}}}}}})
    # What the plugin itself gives: other plugins can ask the server who has been where, and who beat whom.
    for what in [f'found/{b}' for b in NEW] + [f'beat/{b}' for b in BOSSES]:
        put(f'{NS}/advancement/{what}', {'criteria': {'done': {'trigger': 'minecraft:impossible'}}})
