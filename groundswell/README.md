# Groundswell

The oceans move, for Java and Bedrock players alike, without a mod.

All of the open sea round you rolls: long see-through hills of water with foam on their crests,
four blocks from the lowest water to the highest, more when it rains and most in a thunderstorm. There is
no flat water between them. Toward land the sea sinks and grows calm, and on rivers, ponds and on
shore there are no waves at all.

- **Boats and rafts** go up and down with it, rowed or empty.
- **Swimmers** are carried over the top. Who dives stays under it.
- **Ships built with [Tidewright](../tidewright)** rise and fall with the sea. Round a ship it is a little
  lower, but in heavy weather water may still show on a low deck.
- Warm and cold seas have colours of their own.
- `/waves off` takes all this from your own sight, `/waves on` brings it back.

Nothing in the world changes: the moving sea lies on the still one, no block is ever placed, and
nothing on land gets wet.

## For server owners

`plugins/groundswell/config.toml` sets how high the sea is in each weather, how far from land it
begins to rise, how far round a player it moves, and whether it lifts boats and swimmers. It only
moves near players: about 60 models for each, which players close to each other share. A smaller
`reach` is easier on phones.

Rowed boats ride the sea, and Bedrock players see it at its right size, from Flint's plugin API
0.102 on. Blending see-through water on Bedrock needs a Flint that does that for models as well.

## How it works

- `tools/groundswell/gen.py` draws the sea as 3 by 3 tiles that join on all sides, and writes
  `assets/shapes.txt`, which tells the plugin how high it is where. Run it after a change, and never
  edit `assets/` by hand.
- A tile is one item display with a model of 24 by 24 blocks, drawn at an eighth of its size, as
  the game draws no larger models. Higher seas are the same tiles, larger. All of them run east, told every
  three ticks where to go, and the game glides them there.
- `coast.rs` reads the sea's surface round players in squares of 4 by 4 blocks and works out how
  far each is from land. Near land a tile is sunk so deep that nothing of it comes over the shore. Where
  the next tile lies lower, one with sides takes its place.
- The world's water does not rise, so `ride.rs` gives what floats the speed that keeps it on top of
  the sea, every three ticks. A boat somebody rows is moved by their own game, which is told that speed.
- Ships hear `groundswell:lift` with `<structure id> <blocks>`.

Tests: `tools/groundswell_bot.py`, `tools/groundswell_bedrock.js`, and the part `waves` of
`tools/tidewright_bot.py`.
