#!/usr/bin/env python3
"""Photographs a plugin's buildings in the real Java game: from its four corners, and cut
open from two sides, six pictures on one sheet each.

    python3 tools/structures/photo.py <flint binary> <plugin folder> <output folder> [name ...]
        [--plugins <folder of .wasm>]   needed when buildings hold the plugins' own blocks
        [--around]                      eight sides and from above, instead of the cuts
        [--dry]                         without water, for buildings at the bottom of the sea
        [--at x,y,z]                    a close look at one place of a building (coordinates
                                        as check.py gives them), from four sides

Needs what tools/java_client/setup.sh installs. Starts a flat server, a screen (:77, or
MC_DISPLAY) and the game, and stops them again. Water and lava in the cut pictures are
glass, so that they do not run out. What lies under the ground shows in the cuts only.
FLINT_VANILLA_DIR: a folder the server keeps Mojang's data in, to download it only once.
"""
import json, math, os, shutil, signal, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, '../emberdeep')]
import common, parts

W, H, SIZE = 854, 480, 48
GROUND = -61  # the grass of a flat world
STEP = 512


def template(b):
    """The bytes of a template of blocks whose places count from 0."""
    pal, idx, blocks = [], {}, []
    for p in sorted(b, key=lambda p: (p[1], p[2], p[0])):
        if b[p] not in idx:
            idx[b[p]] = len(pal)
            pal.append(common.state(b[p]))
        blocks.append({'pos': list(p), 'state': idx[b[p]]})
    size = [max(p[i] for p in b) + 1 for i in range(3)]
    return common.nbt({'size': size, 'palette': pal, 'blocks': blocks, 'entities': [], 'DataVersion': common.DATA_VERSION})


class Stage:
    def __init__(self, flint, wasm):
        self.dir = tempfile.mkdtemp(prefix='photo.')
        self.pack = os.path.join(self.dir, 'world/datapacks/look')
        os.makedirs(self.pack + '/data/look/structure')
        json.dump({'pack': {'description': 'look', 'pack_format': 129, 'min_format': 1, 'max_format': 999}}, open(self.pack + '/pack.mcmeta', 'w'))
        os.makedirs(self.dir + '/plugins')
        for f in os.listdir(wasm) if wasm else ():
            if f.endswith('.wasm'):
                shutil.copy(os.path.join(wasm, f), self.dir + '/plugins')
        self.flint, self.n, self.places = flint, 0, []

    def add(self, blocks, lift):
        """Blocks to stand somewhere of their own; gives the corner they count from."""
        org = (self.n * STEP + 256, lift, 256)
        self.n += 1
        tiles, y0 = {}, min(p[1] for p in blocks)  # from the lowest block: nothing can be put below the world
        for (x, y, z), s in blocks.items():
            p = (x, y - y0, z)
            t = tuple(v // SIZE for v in p)
            tiles.setdefault(t, {})[tuple(p[i] - t[i] * SIZE for i in range(3))] = s
        put = []
        for t, b in sorted(tiles.items(), key=lambda v: v[0][1]):
            name = f'{self.n}_{"_".join(map(str, t)).replace("-", "m")}'
            open(f'{self.pack}/data/look/structure/{name}.nbt', 'wb').write(template(b))
            put.append(f'place template look:{name} ' + ' '.join(str(org[i] + t[i] * SIZE + (y0 if i == 1 else 0)) for i in range(3)) + ' none none 1.0 0 strict')
        self.places.append(put)
        return org, put

    def start(self):
        port = 25900 + os.getpid() % 90
        open(self.dir + '/flint.toml', 'w').write(f'level_type = "flat"\nseed = "1"\ngenerate_structures = false\nonline_mode = false\nallow_flight = true\nspawn_protection = 0\n[java]\nbind = "127.0.0.1:{port}"\n[bedrock]\nbind = "127.0.0.1:{port + 1000}"\n')
        self.log = open(self.dir + '/log.txt', 'a')
        env = dict(os.environ, FLINT_VANILLA_DIR=os.environ.get('FLINT_VANILLA_DIR', '/tmp/vanilla'))
        self.server = subprocess.Popen([os.path.abspath(self.flint)], cwd=self.dir, stdin=subprocess.PIPE, stdout=self.log, stderr=subprocess.STDOUT, env=env, text=True)
        self.wait('Bedrock Edition listening', 120)
        for c in ('gamerule send_command_feedback false', 'gamerule advance_time false', 'gamerule advance_weather false', 'gamerule spawn_mobs false', 'gamerule random_tick_speed 0', 'gamerule block_drops false', 'time set noon', 'weather clear'):
            self.say(c)
        self.screen = os.environ.get('MC_DISPLAY', ':77')
        self.x = None
        if not os.path.exists('/tmp/.X11-unix/X' + self.screen[1:]):
            self.x = subprocess.Popen(['Xvfb', self.screen, '-screen', '0', '1024x600x24', '+extension', 'GLX', '+render', '-noreset'], stderr=subprocess.DEVNULL)
            time.sleep(1.5)
        game = os.path.join(self.dir, 'game')
        os.makedirs(game)
        open(game + '/options.txt', 'w').write('renderDistance:14\nsimulationDistance:5\nmaxFps:20\ngraphicsMode:0\nenableVsync:false\nonboardAccessibility:false\nskipMultiplayerWarning:true\njoinedFirstServer:true\ntutorialStep:none\npauseOnLostFocus:false\nguiScale:2\nnarrator:0\nrenderClouds:"false"\ngamma:1.0\nbobView:false\nfovEffectScale:0.0\nchunkSectionFadeInTime:0.0\nresourcePacks:[]\n')
        for again in range(4):
            self.game = subprocess.Popen(['bash', os.path.join(HERE, '../java_client/client.sh'), 'Looker', str(port)], env=dict(os.environ, MC_DISPLAY=self.screen, MC_HOME=game), stdout=open(self.dir + '/game.txt', 'w'), stderr=subprocess.STDOUT, start_new_session=True)
            self.wait('Looker', 180, ' joined', lambda: self.x11('xdotool', 'mousemove', '357', '376', 'click', '1'))
            time.sleep(4)
            # Now and then the game drops out while it joins (chunks come before it is ready).
            if not self.dropped():
                break
            os.killpg(self.game.pid, signal.SIGTERM)
            self.game.wait()
            self.log.truncate(0)
            self.log.seek(0)
        else:
            raise SystemExit('the game was dropped four times while it joined')
        self.say('gamemode spectator Looker')
        self.say('effect give Looker night_vision infinite 0 true')
        time.sleep(1)
        self.x11('xdotool', 'mousemove', '512', '300', 'key', 'F1')

    def dropped(self):
        return 'no outbound protocol' in open(self.dir + '/game.txt', errors='replace').read() or any('Looker' in l and ' left' in l for l in open(self.dir + '/log.txt', errors='replace'))

    def x11(self, *cmd):
        return subprocess.run(cmd, env=dict(os.environ, DISPLAY=self.screen), stderr=subprocess.DEVNULL)

    def wait(self, word, limit, also='', again=None):
        end = time.time() + limit
        while time.time() < end:
            if any(word in l and also in l for l in open(self.dir + '/log.txt', errors='replace')):
                return
            if self.server.poll() is not None:
                break
            if again:
                again()
            time.sleep(1)
        raise SystemExit(f'no "{word}" in {self.dir}/log.txt')

    def say(self, c):
        self.server.stdin.write(c + '\n')
        self.server.stdin.flush()

    def stand(self, org, put):
        self.say(f'tp Looker {org[0]} 60 {org[2]}')
        self.say(f'forceload add {org[0] - 80} {org[2] - 80} {org[0] + 127} {org[2] + 127}')
        time.sleep(2.5)
        for c in put:
            self.say(c)
        time.sleep(1.5)

    def shoot(self, box, yaw, pitch, file, wait=1.4, near=None):
        """From the direction `yaw` (0: from the south, 90: from the east), `pitch` above."""
        a, e = math.radians(yaw), math.radians(pitch)
        back = (math.sin(a) * math.cos(e), math.sin(e), math.cos(a) * math.cos(e))
        mid = [(box[0][i] + box[1][i] + 1) / 2 for i in range(3)]
        right, up = (math.cos(a), 0, -math.sin(a)), (-math.sin(a) * math.sin(e), math.cos(e), -math.cos(a) * math.sin(e))
        ty = math.tan(math.radians(35)) * .93
        tx = ty * W / H
        d = near or 4
        for k in range(8):
            c = [(box[0][i] if k >> i & 1 else box[1][i] + 1) - mid[i] for i in range(3)]
            dot = lambda v: sum(c[i] * v[i] for i in range(3))
            d = d if near else max(d, dot(back) + max(abs(dot(right)) / tx, abs(dot(up)) / ty))
        eye = [mid[i] + back[i] * d for i in range(3)]
        low = max(0, GROUND + 1.5 - eye[1])
        eye[1] += low
        self.say('tp Looker %.2f %.2f %.2f facing %.2f %.2f %.2f' % (eye[0], eye[1] - 1.62, eye[2], *mid))
        time.sleep(wait)
        # Only as much of the screen as the building fills.
        x0, y0, x1, y1 = 0, 0, W, H
        if not near and not low:
            f = H / 2 / math.tan(math.radians(35))
            seen = []
            for k in range(8):
                c = [(box[0][i] if k >> i & 1 else box[1][i] + 1) - mid[i] for i in range(3)]
                dot = lambda v: sum(c[i] * v[i] for i in range(3))
                far = d - dot(back)
                seen.append((W / 2 + dot(right) / far * f, H / 2 - dot(up) / far * f))
            x0, x1 = max(0, min(q[0] for q in seen) - 12), min(W, max(q[0] for q in seen) + 12)
            y0, y1 = max(0, min(q[1] for q in seen) - 12), min(H, max(q[1] for q in seen) + 12)
        self.x11('import', '-window', 'root', '-crop', f'{int(x1 - x0)}x{int(y1 - y0)}+{int(85 + x0)}+{int(60 + y0)}', '+repage', file)
        return (x1 - x0) / (y1 - y0)

    def stop(self):
        for p in (getattr(self, 'game', None), ):
            if p:
                os.killpg(p.pid, signal.SIGTERM)
        if getattr(self, 'server', None):
            self.server.terminate()
        if getattr(self, 'x', None):
            self.x.terminate()
        shutil.rmtree(self.dir, ignore_errors=True)


GLASS = {'water': 'light_blue_stained_glass', 'lava': 'orange_stained_glass', 'bubble_column': 'light_blue_stained_glass'}


def main(args):
    def flag(name, value=False):
        if name not in args:
            return None
        i = args.index(name)
        args.pop(i)
        return args.pop(i) if value else True
    wasm, around, spot = flag('--plugins', True), flag('--around'), flag('--at', True)
    dry = flag('--dry')
    flint, data, out = args[:3]
    data = os.path.join(data, 'data') if os.path.isdir(os.path.join(data, 'data')) else data
    os.makedirs(out, exist_ok=True)
    stage, todo = Stage(flint, wasm), []
    for w in parts.load(data, args[3:]):
        lo, hi = w.box()
        g = w.ground if w.ground is not None and w.ground <= hi[1] else None
        base = lo[1] if g is None else g
        whole = {p: s for p, s in w.b.items() if p[1] >= base and p[0] >= lo[0] - 8}
        if dry:
            whole = {p: s.replace('waterlogged=true', 'waterlogged=false') for p, s in whole.items() if not s.startswith(('water', 'seagrass', 'bubble_column'))}
        lift = GROUND + (1 if g is None else 0) - base
        if spot:
            at = [int(v) for v in spot.split(',')]
            org, put = stage.add(whole, lift)
            box = [[org[i] + at[i] - 1 for i in range(3)], [org[i] + at[i] + 1 for i in range(3)]]
            todo.append((w, [(org, put, box, y, p, 7) for y, p in ((45, 20), (135, 20), (225, 20), (315, 20))]))
            continue
        org, put = stage.add(whole, lift)
        box = [[org[0] + lo[0], org[1] + max(lo[1], base), org[2] + lo[2]], [org[i] + hi[i] for i in range(3)]]
        if around:
            views = [(org, put, box, y, p, None) for y, p in ((0, 10), (45, 25), (90, 10), (135, 25), (180, 10), (225, 25), (270, 10), (315, 25), (0, 80))]
        else:
            views = [(org, put, box, y, 22, None) for y in (45, 135, 225, 315)]
            for axis, yaw in ((2, 0), (0, 90)):
                mid = (lo[axis] + hi[axis]) // 2
                half = {p: GLASS.get(s.split('[')[0], s) for p, s in w.b.items() if p[axis] <= mid and s != 'air'}
                o, q = stage.add(half, GROUND + 1 - lo[1])
                box = [[o[i] + lo[i] for i in range(3)], [o[i] + (mid if i == axis else hi[i]) for i in range(3)]]
                views.append((o, q, box, yaw, 12, None))
        todo.append((w, views))
    try:
        stage.start()
        for w, views in todo:
            name, last, files, shape = w.name.split(':')[-1].replace('/', '_'), None, [], []
            if stage.dropped():
                raise SystemExit('the game lost its connection')
            for k, (org, put, box, yaw, pitch, near) in enumerate(views):
                fresh = org != last
                if fresh:
                    stage.stand(org, put)
                    last = org
                files.append(f'{stage.dir}/{k}.png')
                shape.append(stage.shoot(box, yaw, pitch, files[-1], 3.5 + len(w.b) / 12000 if fresh else 1.4, near))
            wide = 2 if len(files) == 4 else 3 if sum(shape) / len(shape) > .8 else len(files)
            high = min(620, int(1536 / wide / min(shape)))
            subprocess.run(['montage', *files, '-tile', f'{wide}x', '-geometry', f'{1536 // wide}x{high}+3+3', '-quality', '88', f'{out}/{name}.jpg'], check=True)
            print(name, flush=True)
    finally:
        stage.stop()


if __name__ == '__main__':
    main(sys.argv[1:])
