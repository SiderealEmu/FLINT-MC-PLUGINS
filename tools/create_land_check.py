import sys
sys.path.insert(0, sys.argv[1])
import javabot
from plugin_bot import join
javabot.setup("127.0.0.1", 25581, "/tmp/botout2", {})
op = join("CreateOp", "/tmp/botout2")
op.run("gamerule spawn_mobs false"); op.run("difficulty peaceful")
tot = {}
for (x, z) in [(0, 0), (200, 0), (0, 200), (-200, -200), (400, 400), (-400, 300)]:
    op.run(f"tp CreateOp {x} 120 {z}", 3.0); op.move(x, 120, z); op.pump(6.0)
    for b in ["minecraft:iron_ore", "create:zinc_ore", "create:deepslate_zinc_ore", "create:crimsite", "create:asurine", "create:ochrum", "create:veridium", "create:scoria", "create:limestone"]:
        n = 0
        for y0 in range(-64, 80, 16):
            r = op.run(f"fill {x-16} {y0} {z-16} {x+15} {y0+15} {z+15} air replace {b}", 0.4)
            for line in r:
                import re
                m = re.search(r"(\d+) block", line)
                if m: n += int(m.group(1))
        tot[b] = tot.get(b, 0) + n
    print(x, z, tot, flush=True)
