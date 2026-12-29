#!/usr/bin/env python3
"""Makes all icons of the panels as wide as they are for Java's fonts:

    python3 tools/icon_edges.py [check]

The game moves the pen behind a letter by its last column that has something in it. So each icon
(16 by 16) gets a dot in its last column that is too faint to be seen. Run it after new icons are drawn;
`check` only says which ones need it.
"""

import glob
import os
import re
import sys

from PIL import Image

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")


def icons():
    found = set(glob.glob(os.path.join(ROOT, "shared/panels/assets/icons/*.png")))
    # A plugin's own are those it includes from its folder of icons.
    found |= set(glob.glob(os.path.join(ROOT, "plugins/*/assets/icons/*.png")))
    return sorted(found)


if __name__ == "__main__":
    bad = []
    for path in icons():
        im = Image.open(path)
        if im.size != (16, 16):
            continue
        im = im.convert("RGBA")
        if any(im.getpixel((15, y))[3] for y in range(16)):
            continue
        bad.append(os.path.relpath(path, ROOT))
        if "check" not in sys.argv:
            im.putpixel((15, 15), (0, 0, 0, 1))
            im.save(path, optimize=True)
    print(f"{len(bad)} icons {'need' if 'check' in sys.argv else 'got'} a last column")
    sys.exit("check" in sys.argv and bool(bad))
