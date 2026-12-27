# Handiwork

Workbenches with depth, that show what lies in them and on them, with nothing to install, on Java and on Bedrock.

- **Furnaces, smokers and blast furnaces** have a deep mouth: what cooks is above, the fuel lies in
  the fire below, and what is done on the shelf between them. The fire burns when it burns.
- **Crafting tables**: the recipe lies on the table in its three rows as somebody puts it down, turned to
  where they stand, and what it would make floats over it. Everyone near sees it.
- **Smithing and cartography tables, looms, anvils, grindstones, stonecutters and enchanting tables** show
  what the player there is working on.
- **Jukeboxes** have the record on them, which turns while it plays. **Brewing stands** show what is brewed,
  **crafters** that look up what is in them.
- Tables, looms and fletching tables have legs, rims, tools and threads that stand out of the block.

## What stays as it is

The blocks are the game's own: hoppers, comparators, Create's arms and everything else treat them as always, and one
still walks against the plain block. Where another block stands right before a furnace or on a table, the parts there are left out.
Nothing is saved with the world, so it is as it was without the plugin.

## Settings

`plugins/handiwork/config.toml`: parts, items, the floating result and the knock at crafting on or off, single benches
to leave alone, how near one has to be (32 blocks) and how many benches show it at a time (200, the nearest
first). `/handiwork` (operators) says how many there are and what they cost.

## How it works

Flint tells of every bench in the land in play (`follow_blocks`). The parts are models of this plugin's own, which
stand in the place before or above the block, where there is light; the items are item displays. What
a block holds is read twice a second near a player, every two seconds further off, and right after somebody moved something in it. What lies on a crafting table's screen the
game keeps to the player, so that is followed move by move (`on_move_items`). Displays never glide or turn by
themselves, since a real Bedrock client loses those. A record is a model, which may.

If another plugin forbids a move on a crafting table, the item may show there until the next move or until the screen is closed.

`assets/` is made by `tools/gen_handiwork.py`, pictures and models, all our own. How large each item is
comes from Heft (`plugins/heft/src/shape.rs`).

## Tests

`cargo test -p handiwork`, then `tools/handiwork_bot.py` on a running server (see the top of the file).
