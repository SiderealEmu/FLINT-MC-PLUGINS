# Groundswell

The oceans move, for Java and Bedrock players alike, without a mod.

All of the open sea round you is made of blocks of water that rise and sink as the waves go by, with
foam on the crests: up to five blocks from the lowest water to the highest, more when it rains and
most in a thunderstorm. Waves build up where swells meet, roll on and sink away again, as on a real sea, and
there is no flat water between them. Toward land the sea sinks and grows calm, and on rivers, ponds and on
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
moves near players: about 1,100 models for each on Java and 450 on Bedrock, where all of it ends
sooner, for the sake of phones. Players close to each other share them. A smaller `reach` makes it fewer.

Rowed boats ride the sea from Flint's plugin API 0.102 on. For Bedrock players to see it move, Flint
has to draw a model's `translation` there ("Models" in its plugin documentation says so).

## How it works

- `swell.rs` says how high the sea is where and when. It adds up eight swells, each running its own way
  at its own speed, long ones faster.
- The sea is drawn in pieces of 2 by 2 blocks: one item display with one of four models, level or in
  steps, turned the way the sea slopes. The blocks are one wide near a player, then the same models are drawn
  twice and four times as large. Every half second or so a piece is told how high it is going to be, and
  the game glides it there.
- `tools/groundswell/gen.py` draws the models and pictures. Never edit `assets/` by hand. The names of the
  models end in numbers, which makes those of one colour a family for Bedrock.
- `coast.rs` reads the sea's surface round players in squares of 4 by 4 blocks and works out how
  far each is from land. Near land the water is low and thin, and where there is land no piece is shown.
- The world's water does not rise, so `ride.rs` gives what floats the speed that keeps it on top of
  the sea, every three ticks. A boat somebody rows is moved by their own game, which is told that speed.
- Ships hear `groundswell:lift` with `<structure id> <blocks>`.

Tests: `tools/groundswell_bot.py`, `tools/groundswell_bedrock.js`, and the part `waves` of
`tools/tidewright_bot.py`.
