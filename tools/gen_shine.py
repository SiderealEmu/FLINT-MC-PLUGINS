#!/usr/bin/env python3
"""Works out which parts of Create's pictures are metal, by the colours tools/gen_textures.py
draws metal with, and writes how they take light. The pictures themselves stay as they are.

    python3 tools/gen_shine.py        # writes plugins/create/assets/shine/

`<name>_s.png` is for Java (labPBR 1.3: smoothness, reflectance), `<name>_m.png` for Bedrock's
Vibrant Visuals (metalness, glow, roughness, subsurface). Pictures with hardly any metal get none.
No metal is smoother on Bedrock than the game's own (roughness 55), so that the sun in it stays bearable.
Run it again after changing the pictures.
"""

import re
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent.parent / "plugins/create/assets"

# Colour, how smooth it is, and whether it is bare metal (or stone with metal in it).
METALS = [
    ([(200, 200, 200), (216, 216, 216), (176, 176, 176)], 0.78, True),  # iron
    ([(240, 200, 60), (252, 220, 90), (210, 168, 40)], 0.80, True),  # gold
    ([(214, 120, 80), (232, 146, 104), (180, 96, 64)], 0.74, True),  # copper
    ([(228, 186, 92), (244, 206, 118), (200, 156, 64)], 0.78, True),  # brass
    ([(184, 204, 196), (200, 220, 212), (160, 182, 174)], 0.74, True),  # zinc
    ([(90, 92, 94), (140, 142, 144), (110, 112, 120), (120, 120, 124)], 0.72, True),  # shafts, iron's edges
    ([(160, 120, 20), (130, 64, 40), (140, 100, 36), (96, 116, 110)], 0.66, True),  # the darker edges
    ([(70, 72, 78), (78, 90, 112), (88, 100, 122), (70, 82, 102), (110, 120, 140), (150, 160, 176)], 0.66, True),  # girders, vaults
    ([(122, 124, 122), (136, 138, 135), (150, 152, 148), (110, 112, 110)], 0.52, False),  # andesite alloy
]
# Wool, card, stone and food in the same colours.
NOT = re.compile(
    r"(.*_sail|.*_door_.*|.*_trapdoor|.*_seat|.*_ore|.*filter|clipboard|super_glue|incomplete_.*|minecart_.*|.*_boots|.*_helmet|.*backtank|linked_controller|precision_mechanism|cardboard.*|bound_.*|crimsite|limestone|ochrum|scor.*|veridium|asurine|rope|belt_(side|top)|elevator_belt|"
    r"millstone_.*|crushing_wheel_.*|.*water_wheel.*|sail_frame|clock_.*|rose_quartz.*|small_rose.*|raw_.*|crushed_.*|.*track_.*|"
    r"experience_.*|toolbox_side|schematic.*|placard|postbox_front|white_.*|light_gray_.*|yellow_.*|orange_.*)$"
)


def look(rgb):
    best = min(((sum((a - b) ** 2 for a, b in zip(rgb, c)), smooth, bare) for colors, smooth, bare in METALS for c in colors))
    return best[1:] if best[0] <= 12**2 else None


def main():
    out = HERE / "shine"
    out.mkdir(exist_ok=True)
    for old in out.glob("*.png"):
        old.unlink()
    made = 0
    for path in sorted(HERE.glob("*.png")):
        im = Image.open(path).convert("RGBA")
        # (Items lie in the same folder; they are not drawn as squares.)
        opaque = sum(a > 127 for a in im.getchannel("A").tobytes())
        if NOT.match(path.stem) or opaque < im.width * im.height * 0.6:
            continue
        java, bedrock, metal = Image.new("RGBA", im.size), Image.new("RGBA", im.size), 0
        for y in range(im.height):
            for x in range(im.width):
                r, g, b, _ = im.getpixel((x, y))
                smooth, bare = look((r, g, b)) or (0.0, None)
                metal += bare is not None
                java.putpixel((x, y), (round(smooth * 255), 255 if bare else 26 if bare is False else 10, 0, 255))
                bedrock.putpixel((x, y), (255 if bare else 0, 0, max(55, round((1 - smooth) ** 1.2 * 230)) if bare is not None else 230, 0))
        if metal * 8 >= im.width * im.height:
            java.save(out / f"{path.stem}_s.png", optimize=True)
            bedrock.save(out / f"{path.stem}_m.png", optimize=True)
            made += 1
    print(f"{made} pictures with metal")


if __name__ == "__main__":
    main()
