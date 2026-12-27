# Torchlight

Light that moves, as the dynamic lights mods have it, but for Java and Bedrock players alike and with
nothing to install.

- **In the hand**: torches, lanterns, glowstone, lava buckets and every other thing that shines, in either hand or
  on the head, light up what is around. Everybody near sees it. Mobs and people who hold a lamp count, too.
- **On the ground**: dropped items that shine.
- **On fire**: burning players, mobs and arrows.
- **By themselves**: blazes, magma cubes, glow squids, lit TNT, fireballs, spectral arrows, and the glowing creatures of
  Fathoms, Lastlight and Emberdeep.
- **On the move**: lamps on Tidewright's ships, Skywright's airships and Create's machines.
- Torches and other flames go out under water. Lanterns and sea lanterns do not.
- `/lights off` turns it off for you alone, `/lights on` brings it back. The server remembers it. (Java players with a
  dynamic lights mod of their own may want that.)

It is light to see by and nothing else: no block is placed, monsters still come where no real torch stands, and
crops do not grow by it.

## For server owners

`plugins/torchlight/config.toml` says which of these give light, how far and how many a player is shown, how often they
follow, and how bright single items and mobs are. Blocks, other plugins' too, are as bright as they are in the world.

It needs a Flint with plugin API 0.113 or newer.

## How it works

- `plugin.rs` looks round the players twice a second for what gives light, and between those looks only asks where those few
  things are. Each light gets the block of air or still water where the eyes of its carrier are.
- `choose.rs` leaves out what would show nothing: a torch beside a brighter one, and any light in a place that is as
  light already, such as everywhere by day. Each player is told of the nearest 32.
- `glow.rs` has the light of what is no block, and which flames water puts out.
- Flint's `show_lights` does the rest: each player's own game is shown the game's light block there and lights the
  land itself. A real block, a wave of Groundswell or a dry room of Tidewright always goes before it.

The light moves by whole blocks, as the game knows no other. A client mod can blend it more softly.

## Tests

`tools/torchlight_bot.py` plays two Java players with torches, mobs, water and an airship;
`tools/torchlight_bedrock.js` reads what a Bedrock game is told. It has been looked at in the real Java game, not
yet on a Bedrock device.
