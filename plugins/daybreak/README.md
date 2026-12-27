# Daybreak

Makes the world look better, on both editions, from one set of settings: a sun with real shadows, a sky and
mist in its colours, clear water, lava with a glow of its own, reflections on metal, polished stone and wet ground, and leaves,
grass and flowers that move in the wind.
Blocks keep the game's own pictures.

| Player | What they see |
|---|---|
| Bedrock, with Vibrant Visuals on (Settings, Video) | everything |
| Java, with the [companion mod](https://github.com/SiderealEmu/FLINT-MC/tree/main/companion), Iris and Sodium | everything; it goes off again when they leave the server |
| Everyone else | the colours and the fogginess of the waters, the moving leaves and plants, and the shapes of the clouds; the rest is the game as it always was |

The clouds have rounder, bigger groups than the game's own. The pattern (`tools/gen_clouds.py`) is the same picture for
every player, with or without the mod, because a Bedrock pack can change nothing else about them. So nothing else is
changed on Java either: both editions are meant to look alike. Where [Cumulus](../cumulus) draws clouds of its own,
Daybreak leaves the pattern out, from the second start on.

Java players turn the look off with K, and it stays off the next time. Quality has four levels in Iris' screen.

## Settings

`plugins/daybreak/look.txt` is written on the first start and says what each line does. Restart the server after a
change. Both editions follow it, as far as each can.

Water is clear at the surface and murkier with the depth. `water.takes` says how much a block of it swallows of red, green
and blue (Java), `water.deep` how much murk gathers in the deep.

Each water has a colour and a fogginess of its own (`src/seas.rs`), which belong to the biome, so every player sees them:

| Water | Colour | How far one sees in it (blocks) |
|---|---|---|
| Warm, lukewarm ocean | turquoise, light blue | 128, 110 |
| Ocean | blue | 84 |
| Cold ocean | teal | 52 |
| Frozen ocean | pale ice blue | 72 |
| Their deep versions | darker | less, down to 44 |
| Rivers | blue green | 48 |
| Lakes | the colours Bedrock has for them, now on Java too | 110 in the mountains, 72 on plains, 44 in jungles, 30 in badlands |
| Swamps, mangroves | brown green | 18, 24 |

Fathoms' and Wildlands' biomes bring theirs. In the shaders a surface only knows its colour, so from above the green and dark
waters are the murky ones. A world that is there already changes as well, after a restart.

Diving gear, a conduit and night vision clear the water: on Bedrock with a fog for that player alone (in the colour of
the ocean they are in), on Java in the companion mod's shaders (0.14.0 or newer; the colours of the waters need 0.16.0).

## Leaves in the wind

Leaves shake on the block itself: gently all the time, and hard in a storm. With [Tempest](../tempest) a storm is where its wind
is strong (thunderstorms, hail, blizzards, windstorms, tornadoes); without it, wherever the game's own thunder is. Only the
leaves within about four chunks of a player do so, and they change a few chunks at a time. `leaves` in `look.txt` says how
far they move on a usual day and in a storm; `0 0` keeps them still.

Flint makes their pictures from the game's own, which each server reads from Mojang at its first start: neither this
plugin nor its file has any of them. The first start after installing takes a few seconds longer for it, and
players get a new resource pack. On Java with the shaders the outlines of leaves sway too (companion mod 0.18.0). A Bedrock pack cannot
bend blocks, so there the edges of the blocks stay where they are, as they do on Java without the mod.

## Plants in the wind

Grass, ferns, flowers, saplings, bushes and crops sway too, those of our other plugins included (Homegrown's crops): roots
stay where they are, tips lean to and fro, and every few seconds a gust goes by. `plants` in `look.txt` says how far; `0`
keeps them still. In flower pots, in the hand and in the inventory they don't move, and neither do vines, water plants, flat
petals, what grows in the Nether, or corn once it is two blocks high. The pictures come about like those of the leaves.

They sway alike in every weather. Only the shaders on Java bend them further in a storm (companion mod 0.19.0, in which tall
plants also bend in one piece).

## Lava

With the shaders on Java, dark crust drifts on lava in plates of about two blocks, bright cracks glow between them, and hot
places without a crust wander about. It goes by the place in the world, so no block looks like the next. What falls
has less crust and streams down. On Bedrock with Vibrant Visuals lava's surface does not glow by itself; with
Daybreak the bright veins in the game's own picture do and its dark spots hardly. A pack cannot draw anything there that is wider
than a block, so it has no plates. Everyone else sees the game's lava. `lava.crust` and `lava.glow` are in
`look.txt`.

## Building

It needs a Flint server with plugin API 0.147 or newer, which makes lava glow on Bedrock.

## State

- Seen in the official Java game (26.4.1), in all three dimensions, but only with a processor doing the drawing: how
  fast it runs on a real graphics card is not known.
- The Bedrock pack was seen on an Xbox and looks right there. Its light is on the scale of the game's own files, where
  the sun is 100: real lux, as the documentation gives, made the picture brighter until it was white. Settings cannot
  leave that scale. Its water had algae, silt and haze in it at first and looked like mud on a real Bedrock device; it now
  has as little as the game's own (none), and haze only below the surface. That, the colours of the waters and the divers' clear fog were not seen on a real device yet
  (`tools/daybreak_bedrock.js` checks that a scripted player is told of it). Neither were the new clouds, nor the moving leaves and plants.
- On Java, reflections on the game's own blocks go by a list in the companion mod. Create's machines bring their own (`plugins/create/assets/shine`), for both editions; our other plugins' blocks do not shine yet.
- On Bedrock, how each block shines is up to the game's own Vibrant Visuals.
