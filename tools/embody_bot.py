#!/usr/bin/env python3
"""End-to-end test of Embody on a real Flint server, with Flint's own scripted Java client, which
says nothing of the companion mod but reads what the mod would (`flint:own_body`). The server runs in
offline mode with embody.wasm in plugins/:

    python3 tools/embody_bot.py <flint tools folder> <host> <port> <outdir>
"""

import sys

sys.path.insert(0, sys.argv[1])
import javabot  # noqa: E402
from plugin_bot import join, st  # noqa: E402

RESULTS = []


def expect(cond, what):
    print(("PASS " if cond else "FAIL ") + what, flush=True)
    RESULTS.append(bool(cond))


def main():
    javabot.setup(sys.argv[2], int(sys.argv[3]), sys.argv[4], {})
    me = join("Looker", sys.argv[4])

    def told():
        """What the mod heard of the body in play since the last time: a list of yes and no."""
        found = [d for d in me.got(25) if d.startswith(st("flint:own_body"))]
        me.pk.clear()
        return [d[-1] == 1 for d in found]

    def body(what):
        me.pk.clear()
        me.chat.clear()
        me.run(f"body {what}".strip(), 0.7)
        return told(), " ".join(me.chat)

    now, said = body("off")
    expect(now == [False] and "no longer" in said, f"/body off turns it off ({now}, {said})")
    now, said = body("")
    expect(now == [True] and "companion mod" in said, f"/body turns it on again and names the mod ({now}, {said})")
    now, said = body("sideways")
    expect(now == [] and "/body on" in said, f"anything else says how it goes ({now}, {said})")
    body("off")
    me.close()
    me = join("Looker", sys.argv[4])
    me.pump(1.0)
    now = told()
    expect(now == [False], f"it is still off on the next join ({now})")
    now, _ = body("on")
    expect(now == [True], f"/body on ({now})")

    print(f"{sum(RESULTS)}/{len(RESULTS)} passed")
    sys.exit(0 if all(RESULTS) else 1)


main()
