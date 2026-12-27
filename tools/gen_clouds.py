#!/usr/bin/env python3
"""Draws the pattern of Daybreak's clouds for players without its shaders: round heaps of
different sizes with open sky between them. One pixel is one square of cloud (12 blocks on Java), on both editions, and
the picture repeats without a seam.

    python3 tools/gen_clouds.py        # writes plugins/daybreak/assets/clouds.png
"""

from pathlib import Path

import numpy as np
from PIL import Image

SIZE = 256  # (as the game's own: the mod's shaders count on it for how clouds drift)
SHARE = 0.27  # how much of the sky is cloud; the game's own have 0.276


def noise(rng, cells):
    """Smooth noise with `cells` hills across, which goes on over the edges."""
    spots = rng.random((cells, cells))
    at = np.arange(SIZE) * cells / SIZE
    i = at.astype(int)
    f = at - i
    f = f * f * (3 - 2 * f)
    j = (i + 1) % cells
    a = spots[i][:, i] * (1 - f) + spots[i][:, j] * f
    b = spots[j][:, i] * (1 - f) + spots[j][:, j] * f
    return a * (1 - f[:, None]) + b * f[:, None]


def around(m):
    """How many of the nine pixels around each are cloud."""
    return sum(np.roll(m, (x, y), (0, 1)).astype(int) for x in (-1, 0, 1) for y in (-1, 0, 1))


def main():
    rng = np.random.default_rng(11)
    n = noise(rng, 13) * 0.34 + noise(rng, 34) * 0.42 + noise(rng, 71) * 0.24
    cloud = n > np.quantile(n, 1 - SHARE)
    for _ in range(2):  # round, and without crumbs
        cloud = around(cloud) >= 5
    out = np.full((SIZE, SIZE, 4), 255, np.uint8)
    out[..., 3] = cloud * 255
    to = Path(__file__).resolve().parent.parent / "plugins/daybreak/assets/clouds.png"
    to.parent.mkdir(exist_ok=True)
    Image.fromarray(out).save(to)
    print(f"{cloud.mean():.3f} of the sky")


if __name__ == "__main__":
    main()
