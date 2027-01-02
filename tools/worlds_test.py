#!/usr/bin/env python3
"""Checks that plugins do not take the places of an old world for those of a new one, and that
nobody loses anything when a plugin with this check (the crate `worlds`) comes to a server.

    tools/worlds_test.py <flint binary> <folder with the .wasm files> [folder with older .wasm files]

It makes a server, writes something into what every plugin keeps about the world and about its
players, and then starts the server again and again: with the same world, a new one, the old one
once more, a new one with the same seed. With older files, those make the first world, so the
start after that is an update. No player joins. Takes about a minute and a half. FLINT_VANILLA_DIR as in
join_test.sh.
"""

import contextlib
import json
import os
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time

LOC = '{"d":0,"x":9000.5,"y":70.0,"z":9000.5,"yaw":0.0,"pitch":0.0}'
MARK = '{"name":"Test","world":"overworld","x":9000,"y":70,"z":9000,"icon":"pin","color":"#ffffff"}'
WHO = "00000000-0000-0000-0000-00000000000a"
# What lies in each plugin's storage: of the world, and of players or the server.
STORAGE = {
    "caldera": ({"mountain/900": "great minecraft:overworld 9000 70 9000 0", "spare/minecraft:overworld 9000 9000": "minecraft:overworld 9000 9000 30"}, {}),
    "create": ({"cargo/test": "x", "cargofluid/test": "x", "cargobelt/test": "x", "guest/test": "x"}, {}),
    "creel": ({}, {f"log-{WHO}": "fish=pike:1:80;fitted=-,-,-;bait=first;trophies=0;fights=1;gifts=0", "records": "pike:80:Test"}),
    "emberdeep": ({f"boss/{WHO}": "cinder_king 1 9000 44 9000"}, {f"found/{WHO}": "ember_foundry"}),
    "fathoms": ({"bell/0 9000 40 9000": "1", "blessed/0 9000 40 9000": "1"}, {f"beaten/{WHO}/test": "2"}),
    "homestead": ({"claim/900": '{"dimension":"minecraft:overworld","area":[9000,9000,9009,9009],"owner":"' + WHO + '","owner_name":"Test"}'}, {f"player/{WHO}": "60 0"}),
    "horizons": ({"salt": "test"}, {}),
    "landmarks": ({"mark/test/9000 9000": "x", "blessed/0 9000 40 9000": "1"}, {f"found/{WHO}": "test"}),
    "lastlight": ({"mark/test/9000 9000": "x", "blessed/0 9000 40 9000": "1"}, {f"found/{WHO}": "test"}),
    "maps": ({"marker/test": MARK, f"waypoint/{WHO}/test": MARK}, {f"player/{WHO}": '{"size":"large"}'}),
    "mobwright": ({"place/1": "bandit minecraft:overworld 9000.50 70.00 9000.50 0 300 1 40 0", "mob/00000000-0000-0000-0000-0000000000ab": "bandit 0 0.35 5 0 minecraft:overworld 9000 70 9000"}, {}),
    "pastimes": ({f"stand/{WHO}": "minecraft:overworld 9000.5 70 9000.5"}, {f"off/{WHO}": "1"}),
    "regalia": ({}, {f"known/{WHO}": "learnt=roamer;great=1;nether=1;end=0;pouch=-,-,-,-;spell=0;phoenix=0"}),
    "saga": ({"place/test": "x", "spot/test": "x"}, {f"player/{WHO}": "{}"}),
    "seasons": ({"year/test": "x"}, {}),
    "skywright": ({f"crew:{WHO}": "1 0 0 0"}, {}),
    "tempest": ({"snow": "9000,70,9000"}, {}),
    "threshold": ({"links": "[[[0,true,9000,9000,9002,70,72],[0,true,9040,9000,9002,70,72],0]]"}, {}),
    "tidewright": ({f"ship/{WHO}": "Test", "berth/0 9000 63 9000": "Test", f"aboard/{WHO}": "x"}, {}),
    "uniquemobs": ({f"boss/{WHO}": "0 butcher/1//0"}, {f"kills/{WHO}/test": "2"}),
    "townsfolk": ({f"been/{WHO}/9000 9000": "1"}, {f"found/{WHO}": "test"}),
}
# The same in the databases: a table, and the values of a row.
TABLES = {
    "create": ([("parts", (0, 9000, 70, 9000, "create:shaft", "")), ("carried", ("test", "")), ("rides", ("test", "", 0)), ("packages", (7, "Test", ""))], [("schematics", (WHO, "test", ""))]),
    "essentials": ([("homes", (WHO, "home", LOC)), ("places", ("warp", "test", LOC, "x", 1))], [("mail", (1, WHO, "x", 1, 0, 0, "hello")), ("worth", ("minecraft:dirt", 5))]),
    "gravestones": ([("graves", (900, WHO, "Test", "minecraft:overworld", 9000, 70, 9000, "north", "stone", "", 1, 7, "fell", "[]", 0))], []),
    "homegrown": ([("soil", ("minecraft:overworld", 9000, 70, 9000, 1, 2, 0, 0))], []),
    "skills": ([("placed", ("minecraft:overworld", 562, 562, b"abc"))], [("levels", (WHO, "mining", 50, 1.0))]),
    "seasons": ([("land", (562, 562, 3, None))], []),
    "skywright": ([("charges", (0, 9000, 70, 9000, 1.0)), ("marks", (0, 9000, 70, 9000, "Test"))], []),
    "wilderkin": ([("homes", (1, 80, 80, "cave", "bear", 9000, 70, 9000, 9000, 70, 9008, 0))], []),
    "waystones": ([("points", (900, "waystones:stone_waystone", 0, 9000, 70, 9000, 0, "Test", None, "", 1, 0, 0, "", "", 0, 0)), ("known", (WHO, 900, 0, 0, 1))], []),
}
bad = 0


def check(ok, what):
    global bad
    print(("PASS " if ok else "FAIL ") + what, flush=True)
    bad += not ok


def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Server:
    def __init__(self, flint, folder):
        self.flint, self.dir, self.runs = flint, folder, 0
        self.filled = set()
        self.newer = set()

    def install(self, plugins):
        os.makedirs(f"{self.dir}/plugins", exist_ok=True)
        for f in os.listdir(plugins):
            if f.endswith(".wasm"):
                shutil.copy(f"{plugins}/{f}", f"{self.dir}/plugins/{f}")

    def run(self, seed, kill=False, secs=3):
        """Starts the server, and stops it once it stood for a moment. Its log."""
        with open(f"{self.dir}/flint.toml", "w") as f:
            f.write(f'online_mode = false\nseed = "{seed}"\n[java]\nbind = "127.0.0.1:{port()}"\n[bedrock]\nbind = "127.0.0.1:{port()}"\n')
        self.runs += 1
        name = f"{self.dir}/run{self.runs}.log"
        with open(name, "w") as log:
            p = subprocess.Popen([self.flint], cwd=self.dir, stdin=subprocess.PIPE, stdout=log, stderr=log)
            end = time.time() + 120
            while time.time() < end and p.poll() is None and "Bedrock Edition listening" not in open(name).read():
                time.sleep(0.2)
            time.sleep(secs)
            p.send_signal(signal.SIGKILL if kill else signal.SIGINT)
            p.wait(60)
        text = open(name).read()
        want = len([f for f in os.listdir(f"{self.dir}/plugins") if f.endswith(".wasm")])
        got = text.count("Enabled plugin")
        check(got == want, f"run {self.runs}: {got} of {want} plugins run")
        return text

    def storage(self, plugin):
        try:
            kept = json.load(open(f"{self.dir}/plugins/{plugin}/storage.json"))
        except FileNotFoundError:
            kept = {}
        if plugin == "create":  # (Since 0.1.28 what moving structures hold is in the database.)
            with self.db(plugin) as db:
                if db.execute("SELECT 1 FROM sqlite_master WHERE name = 'kept'").fetchone():
                    kept |= dict(db.execute("SELECT name, data FROM kept"))
        return kept

    @contextlib.contextmanager
    def db(self, plugin):
        db = sqlite3.connect(f"{self.dir}/plugins/sqlite.databases/{plugin}.sqlite")
        with contextlib.closing(db), db:
            yield db

    def here(self, plugin):
        """Whether it was there from the beginning (an older set may lack some)."""
        return plugin in self.filled if self.filled else os.path.exists(f"{self.dir}/plugins/{plugin}.wasm")

    def fill(self):
        for plugin, (world, stays) in STORAGE.items():
            if self.here(plugin):
                all_ = self.storage(plugin) | world | stays
                os.makedirs(f"{self.dir}/plugins/{plugin}", exist_ok=True)
                json.dump(all_, open(f"{self.dir}/plugins/{plugin}/storage.json", "w"))
        for plugin, (world, stays) in TABLES.items():
            if self.here(plugin):
                with self.db(plugin) as db:
                    for table, row in world + stays:
                        if not db.execute("SELECT 1 FROM sqlite_master WHERE name = ?", (table,)).fetchone():
                            self.newer.add((plugin, table))  # (An older set had no such table.)
                            continue
                        db.execute(f"INSERT INTO {table} VALUES ({','.join('?' * len(row))})", row)
        if self.here("essentials"):
            with self.db("essentials") as db:
                db.execute("INSERT INTO users (uuid, name, money, data) VALUES (?, 'Test', 500, ?)", (WHO, f'{{"nick":"T","back":{LOC},"loc":{LOC}}}'))
        if self.here("maps"):
            os.makedirs(f"{self.dir}/plugins/maps/web/tiles/test", exist_ok=True)
            open(f"{self.dir}/plugins/maps/web/tiles/test/old.fmt", "w").write("old")
        self.filled = {p for p in STORAGE | TABLES if self.here(p)}

    def look(self, when, there):
        """Whether what is about the world is there, or not; the rest always has to be."""
        wrong = []
        for plugin, (world, stays) in STORAGE.items():
            if self.here(plugin):
                now = self.storage(plugin)
                wrong += [f"{plugin} {k}" for k, v in world.items() if (now.get(k) == v) != there]
                wrong += [f"{plugin} {k} (stays)" for k in stays if k not in now]
        for plugin, (world, stays) in TABLES.items():
            if self.here(plugin):
                with self.db(plugin) as db:
                    for table, row in world + stays:
                        if (plugin, table) in self.newer:
                            continue
                        found = any(r == row for r in db.execute(f"SELECT * FROM {table}"))
                        if found != (there or (table, row) in stays):
                            wrong.append(f"{plugin} table {table}")
        if self.here("essentials"):
            with self.db("essentials") as db:
                money, data = db.execute("SELECT money, data FROM users WHERE uuid = ?", (WHO,)).fetchone()
                if money != 500 or '"nick"' not in data:
                    wrong.append("essentials money or nickname")
                if not there and '"back"' in data:
                    wrong.append("essentials /back")
        check(not wrong, f"{when}: what is about the world is {'there' if there else 'not there'}, the rest stays" + "".join(f"\n     wrong: {w}" for w in wrong))


def together(flint, folder, new, filled):
    """An older server whose owner puts the new files in and begins a new world, in one go."""
    s = Server(flint, folder)
    s.filled = filled
    s.install(new)
    shutil.rmtree(f"{s.dir}/world")
    s.run(333)
    s.look("an update and a new world at once", False)


def main():
    flint, new = os.path.realpath(sys.argv[1]), os.path.realpath(sys.argv[2])
    old = os.path.realpath(sys.argv[3]) if len(sys.argv) > 3 else new
    os.environ.setdefault("FLINT_VANILLA_DIR", "/tmp/vanilla")
    top = tempfile.mkdtemp(prefix="worlds_test.")
    print("in", top)
    s = Server(flint, f"{top}/server")
    world = f"{s.dir}/world"
    tiles = f"{s.dir}/plugins/maps/web/tiles/test/old.fmt"

    s.install(old)
    s.run(111)
    s.fill()
    shutil.copytree(s.dir, f"{top}/both")
    beside = threading.Thread(target=together, args=(flint, f"{top}/both", new, s.filled))
    beside.start()
    s.install(new)
    s.run(111)
    s.look("the update, same world", True)
    s.run(111)
    s.look("a restart", True)
    if s.here("maps"):
        check(os.path.exists(tiles), "the map is kept")

    os.rename(world, f"{top}/first")
    s.run(222)
    s.look("a new world", False)
    if s.here("maps"):
        check(not os.path.exists(tiles) and not os.path.exists(f"{s.dir}/plugins/maps/old"), "its map is drawn anew, the old one is off the disk")
    check("this is a new world" not in s.run(222), "a restart of the new world is no new world")
    s.look("the new world again", False)

    shutil.rmtree(world)
    os.rename(f"{top}/first", world)
    s.run(111)
    s.look("back in the first world", True)

    shutil.rmtree(world)
    s.run(111, kill=True)
    s.run(111)
    s.look("a new world with the same seed, and a crash in it", False)

    beside.join()
    print("FAILED" if bad else "PASS: all of it")
    if not bad:
        shutil.rmtree(top)
    sys.exit(bool(bad))


main()
