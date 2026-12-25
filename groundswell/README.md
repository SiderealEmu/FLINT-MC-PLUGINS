# Groundswell

The oceans move, for Java and Bedrock players alike, without a mod.

All of the open sea round you rises and sinks as the waves go by: seven blocks from the lowest water
to the highest, more when it rains and most in a thunderstorm. Waves build up where swells meet, roll on
and sink away again, as on a real sea, and there is no flat water between them. They are to be seen as far as
the sea is, up to 512 blocks away, also where Flint only sends the surface of the land (`[far_terrain]`).
Near you the water rises by half blocks, so that gentle waves are smooth. It is the game's own
water, so it looks like the rest of the sea, also with [Daybreak](../daybreak) or any other shaders.
Toward land the sea grows calm, with small waves of one block at most, and on rivers, on ponds and on
shore there are none at all.

- **Boats and rafts** go up and down with it, rowed or empty.
- **Swimmers** swim in the waves they see. In a trough you can breathe.
- **Ships built with [Tidewright](../tidewright)** rise and fall with the sea and stay dry inside.
- `/waves off` takes all this from your own sight, `/waves on` brings it back.

Nothing in the world changes: the waves are only shown to players, no block is ever placed, and
nothing on land gets wet.

## For server owners

`plugins/groundswell/config.toml` sets how high the sea is in each weather, how far from land it
begins to rise, how far round a player it moves at its full pace (`reach`, less on Bedrock for the sake of
phones), how far away waves are to be seen at all (`far`), and whether it lifts boats. Beyond `reach` the waves
move slowly, as all of the sea at full pace would be far too much to send. A smaller `reach` takes less of
everything. With 30 players far apart it takes about 5 ms of a tick on four busy cores, where 0.2 took 43.
In a settings file that version 0.1 wrote, the values nobody changed count as the new defaults.

It needs a Flint with `show_sea` (plugin API 0.114). In flat worlds, and where another plugin makes the
land, the sea far away cannot be looked at: there the waves end at `reach`, which the log says once.

## How it works

- `swell.rs` says how high the sea is where and when. It adds up eight swells, each running its own way
  at its own speed, long ones faster.
- `water.rs` makes heights of it that Flint shows (`show_sea`): water over the still sea on a crest, air in a
  trough. Within 96 blocks the sea rises and falls by half blocks (water of level 4), farther away by
  whole ones. (Levels lower than half are not tried: the game draws no side where water meets water, so
  a high step beside shallow water leaves a hole.) Near a player it is told again every 4 ticks, farther away
  more seldom, every 25 seconds at the horizon, and only what changed.
- `coast.rs` reads the sea's surface round players in squares of 4 by 4 blocks and works out how far
  each is from land. For the sea far away a job does that, 16 by 16 chunks at a time, with
  `look_from_farther`, which makes the land from the world's seed where nobody has been. A sandbank with two blocks of water or more over it is sea, and no trough goes down to
  its sand.
- The world's water does not rise, so `ride.rs` gives a boat the speed that keeps it on top of the
  highest water shown under it, every three ticks. A boat somebody rows is moved by their own game, which
  is told that speed.
- Ships hear `groundswell:lift` with `<structure id> <blocks>`. The water under a ship is never shown higher
  than she is lifted, so that her deck stays dry.

Tests: `tools/groundswell_bot.py`, `tools/groundswell_bedrock.js`, and the part `waves` of
`tools/tidewright_bot.py`.
