#!/usr/bin/env python3
"""End-to-end test of the plugins' advancements on a real Flint server, with Flint's own scripted
Java client. The server runs in offline mode with all plugins, a fresh normal world,
allow_flight = true, and ops.json naming FeatOp at level 4:

    python3 tools/advancements_bot.py ops > <server folder>/ops.json
    FLINT_LANG=<vanilla dir>/lang_en.json \\
    python3 tools/advancements_bot.py <flint tools folder> <host> <port> <outdir>

It looks at what the server knows, does what the world plugins' advancements ask for, and reads
the Guide's screen. What the other plugins give is seen in their own tests: afterwards it stands in
the server's folder, in the players' advancements.
"""

import json
import re
import sys

if sys.argv[1] == "ops":
    import hashlib
    import uuid

    h = bytearray(hashlib.md5(b"OfflinePlayer:FeatOp").digest())
    h[6] = (h[6] & 0x0F) | 0x30
    h[8] = (h[8] & 0x3F) | 0x80
    print(json.dumps([{"uuid": str(uuid.UUID(bytes=bytes(h))), "name": "FeatOp", "level": 4, "bypassesPlayerLimit": False}]))
    sys.exit(0)

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from panel_words import Page  # noqa: E402
from plugin_bot import join, wait  # noqa: E402

RESULTS = []
# The tabs' titles, and an advancement of each that a plugin gives itself.
TABS = {
    "Armsmaster": "armsmaster:combo", "Welcome to Create": "create:brass", "Emberdeep": "emberdeep:beat/cinder_king", "Fathoms": "fathoms:pearl", "Landmarks": None,
    "Lastlight": "lastlight:beaten/vesper", "Pangaea": "pangaea:peak", "Skills": "skills:first", "Skywright": "skywright:flying", "The Long Quiet": "saga:chapter/1",
    "Tidewright": "tidewright:cast_off", "Unique Mobs": "uniquemobs:first", "Waystones": "waystones:found", "Wildlands": "wildlands:everything",
}


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    host, port, out = sys.argv[2], int(sys.argv[3]), sys.argv[4]
    javabot.setup(host, port, out, {})
    op = join("FeatOp", out)
    wait(op, "Menu", 10.0)

    def run(line, secs=0.4):
        return " ".join(op.run(line, secs))

    def has(id):
        return "passed" in run(f"execute if entity @s[advancements={{{id}=true}}]").lower()

    def earns(id, what, secs=8):
        """The server looks once a second at where somebody is."""
        for _ in range(secs):
            if has(id):
                break
            op.pump(1.0)
        expect(has(id), f"{what} earns {id}")

    run("gamemode creative")
    for id in ("pangaea:trench", "pangaea:tunnel", "emberdeep:root", "wildlands:everything"):
        expect(not has(id), f"nobody starts with {id}")
    earns("skills:root", "being there")

    # Pangaea: high up, deep down, and through the dark in a boat.
    run("forceload add 0 0 40 40", 3.0)
    run("fill 4 200 4 12 200 12 stone")
    run("tp @s 8 201 8", 0.2)
    op.move(8.5, 201, 8.5)
    earns("pangaea:mountain", "standing at 201")
    expect(not has("pangaea:peak"), "but not the peak")
    run("fill 4 250 4 12 250 12 stone")
    run("tp @s 8 251 8", 0.2)
    op.move(8.5, 251, 8.5)
    earns("pangaea:peak", "standing at 251")
    run("fill 0 -31 0 16 -20 16 stone")
    run("fillbiome 0 -32 0 16 -20 16 minecraft:deep_ocean")
    run("fill 6 -29 6 10 -26 10 air")
    run("tp @s 8 -28 8", 0.2)
    op.move(8.5, -29, 8.5)
    op.pump(3.0)
    expect(not has("pangaea:trench"), "a mine under the sea is no trench")
    run("fill 6 -29 6 10 -26 10 water")
    earns("pangaea:trench", "diving at -29")
    run("fill 0 55 0 16 70 16 stone", 0.6)
    run("fillbiome 0 52 0 16 72 16 minecraft:river")
    run("fill 5 60 5 11 60 11 water")
    run("fill 5 61 5 11 64 11 air", 1.5)
    run("tp @s 8 61 8", 0.3)
    run('summon oak_boat 8.5 61 8.5 {Tags:["feat"]}')
    run("ride @s mount @e[tag=feat,limit=1]", 0.5)
    earns("pangaea:tunnel", "a boat in a dark river")
    run("ride @s dismount")

    # Wildlands: into one of its biomes.
    run("fill 5 60 5 11 64 11 air")
    op.pump(1.0)
    for biome, id in [("lavender_fields", "temperate"), ("peat_bog", "wet"), ("red_desert", "hot")]:
        run("tp @s 8 61 8", 0.2)
        run(f"fillbiome 0 52 0 16 72 16 wildlands:{biome}", 0.5)
        earns(f"wildlands:{id}", biome)
    expect(not has("wildlands:all_wet"), "one of them is not all")

    # Emberdeep: into the Nether, where its lands are.
    run("execute in minecraft:the_nether run tp @s 0 100 0", 6.0)
    earns("emberdeep:root", "going to the Nether")
    run("execute in minecraft:the_nether run fillbiome -8 96 -8 8 112 8 emberdeep:charwood", 1.0)
    earns("emberdeep:lands", "a land of Emberdeep")
    run("execute in minecraft:overworld run tp @s 8 251 8", 3.0)

    # Every plugin's can be given, so the server has read them.
    for tab, id in TABS.items():
        if id:
            said = run(f"advancement grant @s only {id}", 0.4)
            expect(has(id), f"{tab}: {id} ({said[:80]!r})")

    # The Guide's screen.
    page = Page(op)
    op.pk.clear()
    run("advancements", 1.5)
    page.look()
    expect(page.title == "Advancements", f"/advancements opens the screen ({page.title!r}, {page.body[:80]!r})")
    seen = []
    for _ in range(12):
        seen += [n for n in page.names() if n not in seen]
        if "Next page" not in page.names():
            break
        page.click("Next page", 0.4)
    missing = [t for t in TABS if t not in seen]
    expect(not missing, f"with a tab for every plugin (missing: {missing}; {seen})")
    op.pk.clear()
    run("menu", 1.0)
    page.look()
    page.pick("Advancements", 1.5)
    expect(page.title == "Advancements", f"the main menu leads there ({page.title!r})")
    page.pick("Armsmaster", 0.8)
    expect(page.title == "Armsmaster" and "One, Two, Three" in page.names(), f"a tab lists what there is to do ({page.title!r}, {page.names()})")
    page.pick("The Whole Rack", 0.8)
    expect("Not completed yet" in page.body, f"and each has a page ({page.title!r}, {page.body!r})")
    page.pick("Back", 0.8)
    expect(page.title == "Armsmaster", f"which leads back ({page.title!r})")
    page.pick("Back", 0.8)
    expect(page.title == "Advancements", f"and on to the tabs ({page.title!r})")

    print(f"{sum(RESULTS)} of {len(RESULTS)} passed")
    sys.exit(not all(RESULTS))


main()
