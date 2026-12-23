"""What keeps drawn things in one piece. `c` is anything with blocks `b` and a `set`."""


def rod(c, a, b, s):
    """A thin line whose blocks all touch by a side."""
    n = int(max(abs(b[i] - a[i]) for i in range(3)) * 4) + 1
    last = None
    for i in range(n + 1):
        p = [round(a[k] + (b[k] - a[k]) * i / n) for k in range(3)]
        for k in (0, 2):  # to the side first, then up
            if last and p[k] != last[k]:
                last[k] = p[k]
                c.set(*last, s)
        c.set(*p, s)
        last = p


def settle(c, most=12, above=1, gone='air'):
    """A few blocks that hang on nothing or only by a corner, higher than `above`, fall."""
    left = {p for p, s in c.b.items() if s != 'air'}
    groups = []
    while left:
        line = [left.pop()]
        seen = set(line)
        while line:
            x, y, z = line.pop()
            for q in ((x + 1, y, z), (x - 1, y, z), (x, y + 1, z), (x, y - 1, z), (x, y, z + 1), (x, y, z - 1)):
                if q in left:
                    left.discard(q)
                    seen.add(q)
                    line.append(q)
        groups.append(seen)
    main = max(groups, key=len, default=None)
    for seen in groups:
        if seen is not main and len(seen) <= most and min(p[1] for p in seen) > above:
            for p in seen:
                if gone:
                    c.set(*p, gone)
                else:
                    del c.b[p]
