"""The shape of the land: noises, the density function, and which block goes where."""
from common import NS, mc, put

Y = 'y'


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
def N(name, xz=.25, y=0.0): return T('noise', noise=f'{NS}:{name}', xz_scale=xz, y_scale=y)
def lerp(alpha, a, b): return T('lerp', alpha=alpha, first=a, second=b)
def clamp(x, lo, hi): return T('clamp', input=x, min=lo, max=hi)
def ab(x): return T('abs', input=x)
def ramp(y0, v0, y1, v1): return T('gradient', axis='y', from_coordinate=y0, from_value=v0, to_coordinate=y1, to_value=v1)


def smooth(x, points):
    """A curve through (where, value) points, flat at each."""
    return T('spline', spline={'coordinate': x, 'points': [{'location': a, 'value': v, 'derivative': 0.0} for a, v in points]})


def build(biomes):
    noise('heat', -7, 2)
    noise('growth', -7, 2)
    noise('hollows', -7, 2)
    noise('rifts', -7, 3)
    noise('pillars', -5, 2)
    noise('relief', -6, 3)
    noise('ledges', -6, 1)
    noise('patches', -4, 2)
    noise('mottle', -3, 2)

    # The four climates. Rifts are where their noise passes zero: long winding lines.
    df = f'{NS}/worldgen/density_function/'
    put(df + 'heat', T('cache', input=N('heat')))
    put(df + 'growth', T('cache', input=N('growth')))
    put(df + 'hollows', T('cache', input=N('hollows', .2)))
    put(df + 'rifts', T('cache', input=op('sub', 1.0, mul(ab(N('rifts', .12)), 6.0))))

    for tall, height in (('', 128), ('_tall', 192)):
        put(df + 'land' + tall, density(height))
        router = {k: 0.0 for k in ('chunk_surface_level', 'erosion')}
        router |= {
            'temperature': f'{NS}:heat', 'vegetation': f'{NS}:growth', 'continents': f'{NS}:hollows',
            'ridges': f'{NS}:rifts', 'depth': ramp(0, 0.0, height, 1.0),
            'final_density': add(T('squeeze', input=T('upscale', input=mul(T('blend_density', input=f'{NS}:land{tall}'), .64),
                                                      x={'cell_size': 4, 'mode': 'interpolate_linear'},
                                                      y={'cell_size': 8, 'mode': 'interpolate_linear'},
                                                      z={'cell_size': 4, 'mode': 'interpolate_linear'})), T('beardifier')),
        }
        put(f'{NS}/worldgen/noise_settings/nether{tall}', {
            'debug_functions': [], 'default_fluid': 'minecraft:lava', 'disable_mob_generation': False,
            'legacy_random_source': True, 'material_rule': f'{NS}:nether', 'noise': {'height': height, 'min_y': 0},
            'noise_router': router, 'sea_level': 32, 'spawn_target': []})
        put('tall/minecraft/dimension/the_nether' if tall else 'minecraft/dimension/the_nether', {
            'type': 'minecraft:the_nether',  # 256 blocks high already
            'generator': {'type': 'minecraft:noise', 'settings': f'{NS}:nether{tall}', 'biome_source': {**source(biomes), 'preset': None}}})  # merged into the game's file: null takes its preset out
    put(f'{NS}/worldgen/material_rule/nether', materials(biomes))


def density(h):
    up = h - 128
    land = 'minecraft:nether/base_3d_noise'
    # Hollows: the middle of the land opens into halls where the noise is high, and closes
    # to tunnels where it is low.
    middle = lerp(ramp(34, 0.0, 52, 1.0), 0.0, lerp(ramp(88 + up, 1.0, 112 + up, 0.0), 0.0, 1.0))
    hall = mul(middle, smooth(f'{NS}:hollows', [(-.7, .2), (-.3, .08), (0.0, 0.0), (.35, -.26), (.8, -.48)]))
    # The ground: shores and plains instead of one lava lake, and hills that climb into the halls.
    ground = mul(ramp(26, .8, 48, 0.0), smooth(N('relief', .6), [(-.55, -.25), (-.2, .35), (.5, 1.0)]))
    hills = mul(lerp(ramp(40, 1.0, 84, 0.0), 0.0, 1.0), smooth(N('relief', .6), [(.05, 0.0), (.4, .4), (.8, .75)]))
    floor = add(ground, hills)
    # Rifts: canyons cut down to the lava.
    rift = mul(lerp(ramp(24, .2, 34, 1.0), 0.0, lerp(ramp(66, 1.0, 92, 0.0), 0.0, 1.0)), smooth(f'{NS}:rifts', [(.74, 0.0), (.92, -.8), (1.0, -1.1)]))
    # Pillars that hold the halls' roofs, thicker at both ends.
    waist = lerp(ramp(40, 1.0, 64, 0.0), 0.0, 1.0)
    pillar = mul(smooth(N('pillars', .7), [(.42, 0.0), (.6, .75), (.8, 1.1)]), add(.75, mul(waist, .25)))
    # Ledges: every sixteen blocks the walls step out a little.
    steps = T('gradient', axis='y', from_coordinate=0, from_value=-.09, to_coordinate=8, to_value=.09, tiling='mirrored_repeat')
    ledge = mul(steps, clamp(N('ledges', .5), 0.0, .8))
    body = add(land, hall, floor, rift, pillar, ledge)
    roof = lerp(ramp(104 + up, 1.0, 128 + up, 0.0), .9375, body)
    return lerp(ramp(-8, 0.0, 24, 1.0), 2.5, roof)


def source(biomes):
    out = []
    for b in biomes:
        for p in b['at']:
            out.append({'biome': b['id'], 'parameters': {
                'temperature': p.get('t', [-2, 2]), 'humidity': p.get('g', [-2, 2]), 'continentalness': p.get('h', [-2, 2]),
                'erosion': 0.0, 'weirdness': p.get('r', [-2, .72]), 'depth': p.get('y', [0.0, 1.0]), 'offset': p.get('o', 0.0)}})
    return {'type': 'minecraft:multi_noise', 'biomes': out}


# ---------------------------------------------------------------- blocks
def block(s): return T('block', result_state=mc(s))
def when(c, r): return T('condition', if_true=c, then_run=r)
def seq(*r): return r[0] if len(r) == 1 else T('sequence', sequence=list(r))
def over(n, lo, d3=False): return T('noise_threshold', noise=f'{NS}:{n}', min_threshold=lo, max_threshold=1.7976931348623157e308, is_3d=d3)
def deep(n, side='floor'): return T('stone_depth', add_surface_depth=True, offset=0, secondary_depth_range=n, surface_type=side)


def mix(layer, d3=False):
    """'a' or [('a', noise, above), ..., 'rest']."""
    if isinstance(layer, str):
        return block(layer)
    return seq(*[when(over(e[1], e[2], d3), block(e[0])) if isinstance(e, tuple) else block(e) for e in layer])


def materials(biomes):
    rules = ['minecraft:bedrock_floor', 'minecraft:bedrock_roof']
    for b in biomes:
        m = b.get('blocks')
        if not m:
            continue
        r = []
        if 'ceiling' in m:
            r.append(when('minecraft:under_ceiling', mix(m['ceiling'])))
        if 'top' in m:  # one block thick, never where lava covers it
            r.append(when('minecraft:on_floor', when('minecraft:not_underwater', mix(m['top']))))
        if 'floor' in m:
            r.append(when('minecraft:under_floor', mix(m['floor'])))
        if 'bands' in m:
            r.append(when(over('mottle', -.15, True), T('bandlands')))
        r.append(mix(m['body'], True))
        rules.append(when(T('biome', biome_is=b['id']), seq(*r)))
    rules.append('minecraft:nether')
    return seq(*rules)
