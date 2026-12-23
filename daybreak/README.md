# Daybreak

Makes the world look better, on both editions, from one set of settings: a sun with real shadows, a sky and
mist in its colours, clear water, and reflections on metal, polished stone and wet ground. Blocks keep the game's own
pictures.

| Player | What they see |
|---|---|
| Bedrock, with Vibrant Visuals on (Settings, Video) | everything |
| Java, with the [companion mod](https://github.com/SiderealEmu/FLINT-MC/tree/main/companion), Iris and Sodium | everything; it goes off again when they leave the server |
| Everyone else | the game as it always was |

## Clouds

| Player | Shapes | Colours |
|---|---|---|
| Java with the mod | soft heaps with depth, which drift and throw shadows | from the sun and the sky: gold and pink when the sun is low, blue at night, a grey ceiling in rain |
| Java without it | the game's flat boxes, in rounder and bigger groups | the game's own, and warm at sunrise and sunset |
| Bedrock | the same rounder groups, as the game's flat boxes | the game's own; Vibrant Visuals lights them by the sun |

A Bedrock pack can change the shapes only: their height and thickness are the game's, and it has no way to draw soft
ones. The pattern comes from `tools/gen_clouds.py`. The colours on Java are a timeline of the plugin's own, so no
biome, dimension or other plugin's file is changed. The `cloud.` settings are for the mod only.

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
