# Tempest

Weather that is somewhere. A storm forms, drifts with the wind and passes: it pours at your base while the sun shines a
few hundred blocks away. It works alike for Java and Bedrock players, with nothing to install.

- **Twelve kinds of weather**, by the land: drizzle, rain, heavy rain, thunderstorms, fog, hail, blizzards,
  sandstorms, heat waves, windstorms, dead calm and, seldom, a tornado.
- **Air you can see**: fog, flying sand and driving snow close in slowly, and the sky takes their colour.
- **Wind**: it swings between dead calm and a fresh breeze, and storms bring gusts. They shove players who don't sneak,
  empty boats and dropped items. Leaves fly off the trees in a gale.
- **It does things**: blizzards freeze whoever wears no leather and has no fire near, and leave deep snow; hail hurts
  without a helmet; heat makes hungry; lightning goes for what is highest, with sparks a moment before; rain helps
  crops grow.
- **Tornadoes** hang down from the clouds, wander, lift players and mobs, and tear up trees and houses. Stone, iron, and
  all that holds something (chests, furnaces) stay.
- A **weather vane** (copper and an iron ingot) turns with the wind, and a **barometer** (planks, glass pane, compass, redstone)
  shows what comes. Click them to be told in words. Both give redstone, by the wind and by the weather.

`/weather` still works: it brings rain or a storm over everybody, or ends it all. The game's own weather brings
storms of Tempest's.

With [Maps](../maps) beside it, storms are on the map and the web map, each with its ring, sign and name (`maps = false` in the
config leaves them out).

## For server owners

`plugins/tempest/config.toml` says how often storms form, which kinds never do, what the weather does to players, and
what a tornado may tear up (`tears = "all"`, `"nature"` or `"nothing"`). It tears nothing up near the world's spawn, in the places under `spare`, or while the game rule `mob_griefing` is off. In those places the
lightning Tempest sends starts no fires either.

`/tempest` (operators) tells what there is. `/tempest make sandstorm 5 200` makes one here for 5 minutes, 200 blocks to
each side; `/tempest send thunderstorm` has one come; `/tempest show` goes through them all; `/tempest end` ends it all;
`/tempest wind 60` sets the wind of fair weather, `auto` lets it go.

It needs a Flint with plugin API 0.127 or newer. Coloured air is seen on Java 26.1 and newer; the rest on all.

## For other plugins

Tempest publishes these when they change (at most every 2 seconds), once a minute anyway, and when anybody publishes
`tempest:ask`:

- `tempest:storms`: a list of `{"id","kind","dimension","x","z","radius","edge","strength","cover","dark","vx","vz"}`. All of it
  is strongest up to `edge` blocks inside the rim and nothing at `radius`. `cover` and `dark` are the clouds'.
- `tempest:wind`: `{"dimension","x","z","strength","cover","patches":[{"id","x","z","radius","edge","to_x","to_z","strength","vx","vz"}]}`.
  `x`, `z` is the way it blows to. At a place, begin with `(x, z) * strength`; for each patch in order
  `t = clamp((radius - distance) / edge, 0, 1)`, `share = t * t * (3 - 2 * t)` and `wind = wind * (1 - share) + (to_x, to_z) * strength * share`.
  `{"gone":true}` when Tempest stops.
- `tempest:here` at its start and as an answer to `tempest:ask`.

Who wants to know the wind or the storm at a place can leave the sums to the crate `winds` (in `shared/`): Create's windmills,
Skywright's and Tidewright's ships and the people of Townsfolk do.

It listens to `seasons:now` (which season, and in which biomes), `homegrown:here` (then it leaves crops alone),
`caldera:spare` (the places
of another plugin that neither a volcano nor a tornado is to harm, as `plugins/caldera/README.md` has it; Saga's village is asked for by itself), `caldera:ash` (a volcano's ash, seen as dark air) and `cumulus:here` (how high the clouds are).

## How it works

- `storms.rs` has all of the weather apart from any world, going by its own seconds.
- `plugin.rs` tells Flint where it rains (`set_weather_areas`), so that all of the game goes by it: fires, farmland, cauldrons, snow and
  lightning.
- `feel.rs` sees to one player at a time. On Java the fog is a timeline that goes by a clock of its own, of which each
  player is given their own time; on Bedrock it is one of a row of fogs.
- `funnel.rs` draws a tornado as a stack of turning rings, and moves what is near.
- `trees.rs` has leaves fly off the trees near players. The trees' blocks stay as they are.

## Tests

`cargo test -p tempest`, `tools/tempest_bot.py` (what the weather does, with a scripted Java player), `tools/tempest_bedrock.js` (what a
Bedrock player is told of it). Pictures, models and
sounds are made by `tools/gen_tempest.py`; the sounds are filtered noise.
