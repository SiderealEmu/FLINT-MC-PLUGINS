# Daybreak

Makes the world look better, on both editions, from one set of settings: a sun with real shadows, a sky and
mist in its colours, clear water, metal that shines, and finer pictures for the most common blocks.

| Player | What they see |
|---|---|
| Bedrock, with Vibrant Visuals on (Settings, Video) | everything |
| Java, with the [companion mod](https://github.com/SiderealEmu/FLINT-MC/tree/main/companion), Iris and Sodium | everything; it goes off again when they leave the server |
| Everyone else | the block pictures |

Java players turn the look off with K, and it stays off the next time. Quality has four levels in Iris' screen.

## Settings

`plugins/daybreak/look.txt` is written on the first start and says what each line does. Restart the server after a
change. Both editions follow it, as far as each can.

## Building

The pictures in `assets/` are drawn by `tools/gen_daybreak_textures.py`, not taken from the game or another pack.
Run it again after changing it (`python3 tools/gen_daybreak_textures.py preview.png` also makes an overview).

It needs a Flint with `java_file`, `bedrock_file` and `look` in its plugin API (FLINT-MC PR 39).

## State

- Seen in the official Java game (26.4.1), in all three dimensions, but only with a processor doing the drawing: how
  fast it runs on a real graphics card is not known.
- The Bedrock pack follows Microsoft's documentation and a scripted client loads it. Nobody has looked at it in a real
  Bedrock game yet.
- 39 blocks have new pictures. Those of our other plugins, Create's machines first, come next. The side of the grass
  block is still the game's own on Bedrock.
