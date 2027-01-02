# Threshold

Portals you look through. Behind a Nether portal you see the Nether itself, from every side and with everything in it, and
two doorways anywhere in the world can be linked so that one leads straight into the other. On Java and Bedrock alike, and
players install nothing.

- **Doorways.** Build two frames of any solid blocks with an opening of the same size (up to 9 by 9), and use a Threshold Key on
  the frame of the first and then of the second. The side you stand on is the side that faces the other: in at the front of
  the one is out at the front of the other. They may stand in different dimensions, and may be turned any way.
- **Walking through** keeps your speed and the way you look, turned as the doorways are. Mobs, thrown items, arrows, boats and
  carts go through as well.
- **Nether portals** show the Nether, and from there the Overworld. A new one has no portal at its other end yet: the game makes
  it as soon as somebody comes near, and not only when the first one goes through (`make_other_side`). You step through at once
  instead of standing in the purple.
- **What is on the other side** shows as it is: mobs, players with what they wear and hold, armor stands, item frames, paintings,
  dropped items, boats, minecarts, arrows and displays.
- Sneak and use the key on a linked frame to undo it; the key comes back. Breaking the frame ends the link too.

The key is made of two ender pearls, two amethyst shards and a gold ingot: pearls above and below, the shards beside the gold.

## How it works

For everybody near a doorway the plugin works out which blocks of the other side can be seen through the opening from where
their eyes are, and shows them those in the place behind it (`show_blocks`). Nothing in the world changes. What is no block gets a
likeness there that only those who look through the opening can see, and that nobody can touch, take or open. What really stands
behind the frame is hidden from them for as long as it would be in the picture (`set_seen_by`).

The picture has to follow each step, so the plugin is one of the few that ask for speed before all else (`show_blocks_now`, Flint's
plugin API 0.163): the blocks go out in the same tick, and Bedrock games draw those near the player at once. They are worked out for
where the player will be by the time they are on the screen, in each tick in which somebody moves. How deep one sees changes in steps,
and a new far end is there before the old one goes, so that the sky over there stands still while one walks.

## Settings

`plugins/threshold/config.toml` says how far one sees into the other side, from how far away, whether Nether portals are part
of it, how large doorways may be, whether players may link them, and whether the way to the Nether has a loading screen.

`shade = true` is to be tried out, for Bedrock players with Vibrant Visuals: what one sees of the Nether and the End lies where the
Overworld really is, so the sun there throws the shadows of its trees and hills on it. A dark shell around the picture, where the frame
hides it, keeps the sun off for the first 32 blocks. It costs more block changes and has not been seen on a real device yet, so it is off;
`/threshold shade` turns it on and off at once.
`/threshold reload` reads it again; the loading screen changes with the next start of the server.

| Command | What it does | Who |
|---|---|---|
| `/threshold list` | The linked doorways | `threshold.admin` |
| `/threshold unlink <number>` | Makes a pair ordinary doorways again | `threshold.admin` |
| `/threshold reload` | Reads `config.toml` again | `threshold.admin` |
| `/threshold shade` | Keeps your own world's shadows off the other side, or no longer (until the next start) | `threshold.admin` |

## Limits

- One sees at most 64 blocks into the other side, and less from right before a gate with open land behind it, where that would be
  too many blocks to show: about 40 from one block away. Mobs and things show up to 40 blocks in. Behind that is a plain sky.
- The light is an approximation: a room that is dark on the other side is a little brighter through the doorway.
- Up to 32 things show at one doorway, those nearest to it. Ships of Tidewright, Skywright and Create, large bosses, fireworks and
  particles do not, nor do doorways seen through a doorway.
- Shooting and clicking through a doorway hits what is really behind it. Arrows themselves do fly through.
- Going to the Nether and back shows no loading screen to Java players with the newest version of the game, or with Flint's
  companion mod if they play with mods. This needs a Flint from 2026-12-27 on. For Bedrock players the game loads as ever, but
  the resource pack leaves its screen empty, so that they see fog for a moment (not seen on a real device yet). Older versions of
  Java keep the screen, and so does the way to the End. Between two doorways of one dimension there is none.

## Tests

`tools/threshold_bot.py` (Java) and `tools/threshold_bedrock.js` (Bedrock) play it on a running server; Test Bench has the look test
"Threshold: two doorways". `plugins/threshold/tools/gen_assets.py` draws the pictures.
