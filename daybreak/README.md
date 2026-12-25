# Daybreak

Makes the world look better, on both editions, from one set of settings: a sun with real shadows, a sky and
mist in its colours, clear water, and reflections on metal, polished stone and wet ground. Blocks keep the game's own
pictures.

| Player | What they see |
|---|---|
| Bedrock, with Vibrant Visuals on (Settings, Video) | everything |
| Java, with the [companion mod](https://github.com/SiderealEmu/FLINT-MC/tree/main/companion), Iris and Sodium | everything; it goes off again when they leave the server |
| Everyone else | the game as it always was, but for the shapes of the clouds |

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

Diving gear, a conduit and night vision clear the water: on Bedrock with a fog for that player alone, on Java in the
companion mod's shaders (0.14.0 or newer).

## Building

It needs a Flint server with plugin API 0.109 or newer: that lets it give one Bedrock player a fog of their own.

## State

- Seen in the official Java game (26.4.1), in all three dimensions, but only with a processor doing the drawing: how
  fast it runs on a real graphics card is not known.
- The Bedrock pack was seen on an Xbox and looks right there. Its light is on the scale of the game's own files, where
  the sun is 100: real lux, as the documentation gives, made the picture brighter until it was white. Settings cannot
  leave that scale. Its water had algae, silt and haze in it at first and looked like mud on a real Bedrock device; it now
  has as little as the game's own (none), and haze only below the surface. That and the divers' clear fog were not seen on a real device yet
  (`tools/daybreak_bedrock.js` checks that a scripted player is told of it). The new clouds were not seen on a real Bedrock device yet.
- On Java, reflections on the game's own blocks go by a list in the companion mod. Create's machines bring their own (`create/assets/shine`), for both editions; our other plugins' blocks do not shine yet.
- On Bedrock, how each block shines is up to the game's own Vibrant Visuals.
