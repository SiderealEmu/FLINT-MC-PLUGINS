"""The shape of the land: the middle of the End exactly as the game makes it, and beyond the
great gap hills, halls, bridges and isles on the game's own outer islands."""
from base import NS, mc, put

HEIGHT = 256
# The game's outer islands begin 1,024 blocks from the middle; nothing at all lies before them.
FAR = 1000


def noise(name, octave, count=2, amp=0.95):
    put(f'{NS}/worldgen/noise/{name}', {'base_amplitude': amp, 'base_octave': octave, 'octave_count': count})


def T(t, **k):
    return {'type': mc(t), **k}


def op(name, a, b):
    return T(name, left=a, right=b)


def add(*a):
    r = a[0]
    for x in a[1:]:
        r = op('add', r, x)
    return r


def mul(a, b): return op('mul', a, b)
def sub(a, b): return op('sub', a, b)
def least(a, b): return op('min', a, b)
def most(a, b): return op('max', a, b)
def N(name, xz=.25, y=0.0): return T('noise', noise=f'{NS}:{name}', xz_scale=xz, y_scale=y)
def lerp(alpha, a, b): return T('lerp', alpha=alpha, first=a, second=b)
def ab(x): return T('abs', input=x)
def ramp(y0, v0, y1, v1): return T('gradient', axis='y', from_coordinate=y0, from_value=v0, to_coordinate=y1, to_value=v1)
def cell(x, xz, y): return T('upscale', input=x, **{a: {'cell_size': n, 'mode': 'interpolate_linear'} for a, n in (('x', xz), ('y', y), ('z', xz))})


def smooth(x, points):
    """A curve through (where, value) points, flat at each."""
    return T('spline', spline={'coordinate': x, 'points': [{'location': a, 'value': v, 'derivative': 0.0} for a, v in points]})


Y = ramp(0, 0.0, HEIGHT, float(HEIGHT))
OUT = T('distance_to_point', metric='euclidean', point=[0, 0, 0])
ISLANDS = 'minecraft:end/islands'
CHEESE = 'minecraft:end/sloped_cheese'


def far(there, here, at=FAR):
    return T('range_choice', input=T('slice', axis='y', coordinate=0, input=OUT), min_inclusive=0.0, max_exclusive=float(at), when_in_range=here, when_out_of_range=there)


def build(biomes):
    noise('heat', -7, 2)
    noise('growth', -7, 2)
    noise('strange', -7, 2)
    noise('relief', -6, 3)
    noise('halls', -6, 2)
    noise('tunnel_a', -5, 2)
    noise('tunnel_b', -5, 2)
    noise('bridges', -7, 2)
    noise('gaps', -6, 2)
    noise('isles', -6, 2)
    noise('rough', -4, 2)
    noise('patches', -4, 2)
    noise('mottle', -3, 2)

    df = f'{NS}/worldgen/density_function/'
    for climate in ('heat', 'growth', 'strange'):
        put(df + climate, T('cache', input=N(climate, .16)))
    # How high the hills are. They fade out towards an island's edge.
    inside = smooth(ISLANDS, [(.02, 0.0), (.34, 1.0)])
    put(df + 'hills', T('cache', input=mul(inside, add(smooth(N('relief', .35), [(-.15, 0.0), (.25, 16.0), (.7, 58.0)]), smooth(f'{NS}:strange', [(.3, 0.0), (.46, 26.0)])))))
    put(df + 'land', T('range_choice', input=T('slice', axis='y', coordinate=0, input=OUT), min_inclusive=0.0, max_exclusive=float(FAR), when_in_range=old(), when_out_of_range=new()))
    put(df + 'extras', far(most(bridges(), isles()), -1.0, FAR + 140))
    router = {'chunk_surface_level': 0.0, 'erosion': ISLANDS, 'temperature': f'{NS}:heat', 'vegetation': f'{NS}:growth', 'ridges': f'{NS}:strange',
              'continents': far(T('range_choice', input=Y, min_inclusive=-1.0, max_exclusive=6.0, when_in_range=0.0, when_out_of_range=2.0), -2.0), 'depth': storey(),
              'final_density': add(most(T('squeeze', input=cell(mul(T('blend_density', input=f'{NS}:land'), .64), 8, 4)), cell(f'{NS}:extras', 4, 4)), T('beardifier'))}
    put(f'{NS}/worldgen/noise_settings/end', {
        'debug_functions': [], 'default_fluid': 'minecraft:air', 'disable_mob_generation': True, 'legacy_random_source': True, 'material_rule': f'{NS}:end',
        'noise': {'height': HEIGHT, 'min_y': 0}, 'noise_router': router, 'sea_level': 0, 'spawn_target': []})
    put('minecraft/dimension/the_end', {'type': 'minecraft:the_end', 'generator': {'type': 'minecraft:noise', 'settings': f'{NS}:end', 'biome_source': source(biomes)}})
    put(f'{NS}/worldgen/material_rule/end', materials(biomes))


def old():
    """The game's own End."""
    return lerp(ramp(4, 0.0, 32, 1.0), -0.234375, lerp(ramp(56, 1.0, 312, 0.0), -23.4375, CHEESE))


def new():
    # Above its hills the land ends as quickly as the game's does above y 56.
    top = mul(most(sub(sub(Y, 56.0), f'{NS}:hills'), 0.0), -.0915)
    deep = smooth(ISLANDS, [(.1, 0.0), (.3, 1.0)])
    # Wide halls inside the thick islands, and tunnels that lead to them.
    belt = lerp(ramp(12, 0.0, 22, 1.0), 0.0, lerp(ramp(34, 1.0, 46, 0.0), 0.0, 1.0))
    halls = mul(mul(belt, deep), smooth(N('halls', .5), [(.05, 0.0), (.35, -1.1)]))
    near = most(ab(N('tunnel_a', .5, .5)), ab(N('tunnel_b', .5, .5)))
    tunnels = mul(mul(lerp(ramp(10, 0.0, 18, 1.0), 0.0, 1.0), deep), least(mul(sub(near, .085), 14.0), 0.0))
    return lerp(ramp(4, 0.0, 32, 1.0), -0.234375, add(CHEESE, top, halls, tunnels))


def storey():
    """-2 in the halls inside an island, 0 on the land, 2 on the isles above."""
    inside = T('range_choice', input=ISLANDS, min_inclusive=.2, max_exclusive=9.0, when_in_range=ramp(40, -2.0, 48, 0.0), when_out_of_range=0.0)
    return add(inside, ramp(128, 0.0, 138, 2.0))


def bridges():
    """Long natural arches where a noise passes zero, broken here and there."""
    middle = add(57.0, mul(N('relief', .3), 9.0))
    line = mul(sub(.017, ab(N('bridges', .25))), 34.0)
    gap = least(mul(add(N('gaps', .3), .04), 6.0), 0.0)
    return add(line, gap, mul(ab(sub(Y, middle)), -.15), mul(N('rough', 1.0, 1.0), .22))


def isles():
    """A second storey: isles that hang high above the land, flat on top and pointed below."""
    middle = add(166.0, mul(N('growth', .6), 26.0))
    wide = smooth(N('isles', .4), [(.25, -1.0), (.5, 0.0), (.9, 1.2)])
    return add(wide, mul(most(sub(Y, middle), 0.0), -.24), mul(most(sub(middle, Y), 0.0), -.052), mul(N('rough', .8, .8), .3))


def source(biomes):
    out = []
    for b in biomes:
        for p in b['at']:
            out.append({'biome': b['id'], 'parameters': {
                'temperature': p.get('t', [-2, 2]), 'humidity': p.get('g', [-2, 2]), 'continentalness': p.get('c', 2.0), 'erosion': p.get('e', [-2, 2]),
                'weirdness': p.get('s', [-2, 2]), 'depth': p.get('y', [-2, 2]), 'offset': p.get('o', 0.0)}})
    return {'type': 'minecraft:multi_noise', 'biomes': out}


# ---------------------------------------------------------------- blocks
def block(s): return T('block', result_state=mc(s))
def when(c, r): return T('condition', if_true=c, then_run=r)
def seq(*r): return r[0] if len(r) == 1 else T('sequence', sequence=list(r))
def over(n, lo, d3=False): return T('noise_threshold', noise=f'{NS}:{n}', min_threshold=lo, max_threshold=1.7976931348623157e308, is_3d=d3)


def mix(layer, d3=False):
    """'a' or [('a', noise, above), ..., 'rest']."""
    if isinstance(layer, str):
        return block(layer)
    return seq(*[when(over(e[1], e[2], d3), block(e[0])) if isinstance(e, tuple) else block(e) for e in layer])


def materials(biomes):
    rules = []
    for b in biomes:
        m = b.get('blocks')
        if not m:
            continue
        r = []
        if 'top' in m:
            r.append(when('minecraft:on_floor', mix(m['top'])))
        if 'floor' in m:
            r.append(when('minecraft:under_floor', mix(m['floor'])))
        if 'ceiling' in m:
            r.append(when('minecraft:under_ceiling', mix(m['ceiling'])))
        if 'body' in m:
            r.append(mix(m['body'], True))
        rules.append(when(T('biome', biome_is=b['id']), seq(*r)))
    rules.append('minecraft:end')
    return seq(*rules)
