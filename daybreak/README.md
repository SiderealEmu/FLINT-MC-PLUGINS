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
changed on Java either: both editions are meant to look alike.

Java players turn the look off with K, and it stays off the next time. Quality has four levels in Iris' screen.

## Settings

`plugins/daybreak/look.txt` is written on the first start and says what each line does. Restart the server after a
change. Both editions follow it, as far as each can.

## Building

It needs a Flint server with plugin API 0.67, like the other plugins here.

## State

- Seen in the official Java game (26.4.1), in all three dimensions, but only with a processor doing the drawing: how
  fast it runs on a real graphics card is not known.
- The Bedrock pack was once seen on an Xbox, where the picture got brighter until it was white. Its sun was 1,000 times
  as bright as in the game's own files (the documentation gives real lux). All light is on the game's own scale now, and
  settings cannot leave it. That version was not seen on a real Bedrock device yet, and
  neither were the new clouds.
- On Java, reflections on the game's own blocks go by a list in the companion mod. Create's machines bring their own (`create/assets/shine`), for both editions; our other plugins' blocks do not shine yet.
- On Bedrock, how each block shines is up to the game's own Vibrant Visuals.
