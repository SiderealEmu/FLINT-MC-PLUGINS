# Heft

Dropped items have weight. They tumble as they fall, land, and lie on the ground instead of
floating and turning above it, with nothing to install. **On Bedrock items still float and turn**
as in the plain game: they have their weight there too, but do not lie down yet (see below). The idea is that of the mods ItemPhysic and the like; no code of theirs is in here.

- **Lying down**: tools, food and paper lie flat, blocks stand on one side, and things that are
  thin (fences, banners, shields) lie on their flat side. A stack is a small pile.
- **Weight**: metal and stone fall fast, land with a thud and hardly slide. Feathers, paper,
  leaves and wool drift down. Everything else falls as in the plain game.
- **Water**: in still water heavy things sink, the rest bobs on top.
- **Picking up**: by walking over things, as always. They fly to whoever takes them.

An item's weight goes by the words in its name, so it works for the items of other plugins too.

## What stays as it is

The game's own dropped items stay in the world and do all they did: they merge, burn, vanish
after five minutes, and hoppers, belts and mobs take them. Weight keeps out of the way of
machines: it does nothing to what comes out of a dispenser or dropper, to anything that a fan, a
bubble column or a blast moves, or in water that flows. Items that somebody made for show (that
hang in the air, glow, have a tag or can't be picked up) are left alone.

## Settings

`plugins/heft/config.toml`: weight, sinking and sounds on or off, how many pieces a full stack is
drawn as, how many items lie on the ground at a time (400; more than that float as in the plain
game), and the weight of single items. `/heft` (operators) says how many there are and what they
cost.

## How it works

No game lets a server say how a dropped item is drawn. So players are not shown the item
itself, but item displays that go where it goes. Bedrock has no item displays, and what Flint
makes of them does not show on an Xbox. So Bedrock players see the game's own item instead. The
displays are never saved. Items are shown again when the plugin stops, or when nobody is within 60 blocks.
If the server is killed while items lie near a player, and is started again without Heft, those few stay
unseen until somebody walks over them or they vanish.

`data/shapes.txt` has the size of every item, from `tools/gen_item_shapes.py`.

## Tests

`cargo test -p heft`, then `tools/heft_bot.py` (Java) and `tools/heft_bedrock.js` (what a Bedrock player is sent) on a running server (see the top of each file).
