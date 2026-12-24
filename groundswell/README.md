# Groundswell

The oceans move, for Java and Bedrock players alike, without a mod.

All of the open sea round you rises and sinks as the waves go by: seven blocks from the lowest water
to the highest, more when it rains and most in a thunderstorm. Waves build up where swells meet, roll on
and sink away again, as on a real sea, and there is no flat water between them. It is the game's own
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
begins to rise, how far round a player it moves, and whether it lifts boats. It only moves near
players: about 25,000 blocks of water and air are shown to each on Java, and fewer on Bedrock, where the
waves end sooner for the sake of phones. That takes up to 70 kB a second for a player on Java and 115 kB on
Bedrock, before packing. A smaller `reach` makes it less.
In a settings file that version 0.1 wrote, the values nobody changed count as the new defaults.

It needs a Flint that shows a player 65536 blocks at a time (FLINT-MC main 75464794 or newer). On an older one
the waves end nearer to the player, which the log says once, and a deep trough may throw the driver out of
a boat.

## How it works

- `swell.rs` says how high the sea is where and when. It adds up eight swells, each running its own way
  at its own speed, long ones faster.
- `water.rs` makes blocks of it: water over the still sea on a crest, air in a trough. The sea rises and
  falls by whole blocks. Water of the levels between leaves holes, as the game draws no side where water
  meets water. Near a player it is told again every 4 ticks, farther away more seldom, and only what
  changed.
- `coast.rs` reads the sea's surface round players in squares of 4 by 4 blocks and works out how far
  each is from land. A sandbank with two blocks of water or more over it is sea, and no trough goes down to
  its sand.
- The world's water does not rise, so `ride.rs` gives a boat the speed that keeps it on top of the
  highest water shown under it, every three ticks. A boat somebody rows is moved by their own game, which
  is told that speed.
- Ships hear `groundswell:lift` with `<structure id> <blocks>`. The water under a ship is never shown higher
  than she is lifted, so that her deck stays dry.

Tests: `tools/groundswell_bot.py`, `tools/groundswell_bedrock.js`, and the part `waves` of
`tools/tidewright_bot.py`.
