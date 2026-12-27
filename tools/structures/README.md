# Looking at structures

Two tools for the buildings of any plugin here. Both read the plugin's `data` folder, so make its
files first. Buildings that a generator cut into tiles are put together again; pieces the game
picks at random are looked at one by one.

**`check.py`** finds what is wrong with a building without starting the game: half blocks of air
over slabs, posts and walls that end just short of a roof, parts that hang in the air, railings one can slip through, sand over nothing, chests
nobody can open or get to. The list of what it knows is at the top of the file.

    python3 tools/structures/check.py plugins/lastlight
    python3 tools/structures/check.py plugins/lastlight waylight -v

Not every line is a mistake (a wreck has holes), but every line is worth a look.

**`photo.py`** builds them on a flat server and photographs them in the real Java game: from four
corners, and cut open from two sides. It needs what `tools/java_client/setup.sh` installs. About
20 seconds a building.

    python3 tools/structures/photo.py <flint binary> plugins/lastlight /tmp/pictures waylight
    python3 tools/structures/photo.py <flint binary> plugins/lastlight /tmp/pictures --plugins <folder of .wasm>
    python3 tools/structures/photo.py <flint binary> plugins/landmarks /tmp/pictures treehouse/1 --at 5,16,13
    python3 tools/structures/photo.py <flint binary> plugins/fathoms /tmp/pictures whale_fall --dry

`--plugins` is needed when buildings hold a plugin's own blocks. `--around` takes eight sides and
the top instead of the cuts, `--at` goes close to a place `check.py` named.

Check, look at every picture, mend the generator, make the files again, and check once more.
