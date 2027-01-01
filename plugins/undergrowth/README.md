# Undergrowth

More small plants in the whole world, for players of both editions.

- **Fuller looks** for the plants the game has: grass, tall grass, dry grass, ferns, flowers, mushrooms, moss carpets, corals, and
  the roots and sprouts of the Nether. Several stand on one block. Land that exists already changes too, as its blocks stay the same.
- **More of them in new land**: on grassy land, on the floors of mossy caves, in the sea and on reefs, in the
  forests of the Nether and on the islands of the End.
- **Very thick biomes**: savannas, sunflower plains, sparse jungles, and Wildlands' prairies, reed fen and **grass sea**.
- **Four grasses of its own**: sungrass, duskgrass, silvergrass and endgrass.
- Grass **moves in the wind**. Flowers do too where Daybreak is installed.

Nothing runs while the server does: no events, no timers.

## Settings

`config.toml` in the plugin's folder, read at the start of the server. `[looks]` says how full each kind is, `[land]` how much more
grows in new land (0 to 4) and which biomes are very thick.

## Good to know

- The fuller plants are drawn with as many faces as the game's own where that is possible. `thick` and `very_thick` cost more.
- No grass is higher than a player's waist, so nobody can hide in it better than in the game's own tall grass.
- Nothing more grows where snow lies, as snow would not lie there any more.
- If the plugin is taken out, its own four grasses go; the rest of the plants are the game's and stay.
- On Bedrock plants stand in the middle of their blocks, as only the game's own look can be shifted a little from block to block.
- Java has room for few more kinds of plants from plugins, so the grasses are plain crosses without models.

## How it works

`src/looks.rs` writes new models for the game's own blocks; where a picture is the game's, it is only named. `src/land.rs` adds placed
features, and tags of biomes, where biomes of plugins that are not there are passed over. The own pictures are drawn by
`tools/gen_undergrowth.py`. For flowers that sway with several on a block, Flint must know that packs can show a plant too
(a change in FLINT-MC of January 2027); without it they stand still.

## Tests

`cargo test -p undergrowth`, and `testbench/undergrowth.toml` for a look in the game. Seen in the real Java game; not yet on a Bedrock device.
