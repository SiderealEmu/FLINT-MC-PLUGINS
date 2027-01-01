# Creel

A fishing overhaul: many kinds of fish, a fight to reel the strong ones in, and a log to fill.
Java and Bedrock players have nothing to install and get the same.

- **80 kinds of fish**, 76 of them new, in five chapters: rivers, lakes and swamps, coasts, the deep
  sea, and hidden waters (caves, lava in the Nether, and the End). Each has its waters, its
  climate, its time of day, its weather and its favourite bait. A few only bite by a full moon.
  A catch has a length, and is food, cooks, and goes into the recipes of the game's fish.
- **The fight.** Weak fish come up at once, as in the game. A strong one fights, and bars at the top of the
  screen tell how: click to reel, stop before the line is red, look away from where the fish runs to
  tire it, and let go when it leaps. Sneak and click to cut the line.
- **Bait.** Worms turn up in dirt, the other five are made. The bait on the rod brings fish sooner, above all
  those that like it.
- **Tackle.** Two lines, two reels and two hooks. Each goes onto the rod by using it and stays on.
- **The log** (`/fish`) shows every kind, a hint for those not caught yet, your longest of each, and the server's
  records. There are gifts at 10, 25, 40, 60 and 80 kinds, and 12 advancements.

## For the owner

`config.toml` in the plugin's folder is written on the first start and explains itself. `fight.on = false`
makes every bite a catch. `/fish give <item> [player]`, `/fish hook <fish> [cm]`, `/fish log <fish|all>` and
`/fish reload` need the permission `creel.admin` (operators have it).

## With other plugins

- **Waters** go by the names of the biomes, so those of Wildlands, Fathoms, Emberdeep and Lastlight count.
- **Seasons**: some fish keep to a season. Without it they come all year.
- **Skills** gives experience and treasure for a fish that was fought, **Saga** counts it for its tasks.
- **Whatsit** leaves the top of the screen to a fight.

For plugin authors: `creel:caught` is published for every catch, as `<uuid> <fish> <cm> <strength from 1 to 10>
<fought|plain> <x> <y> <z> <dimension>`. A `plain` catch also comes through the server's own fishing event, a
`fought` one only here. `creel:fight` says `<player's entity id> on` or `off`.

## Working on it

- `src/fish.rs` is the list of fish, `src/fight.rs` the fight without a server, with tests that play it.
- `tools/gen_creel.py` draws the pictures and writes `src/art.rs`.
- `tools/creel_bot.py` (Java) and `tools/creel_bedrock.js` play it on a running server, and fight by what the
  bars say. Test Bench has an entry for a look at it.

It needs a Flint server with plugin API 0.156.
