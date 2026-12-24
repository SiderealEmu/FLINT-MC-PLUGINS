# Groundswell

Waves on the oceans, for Java and Bedrock players alike, without a mod.

Far out at sea long blue crests with white foam roll by, up to four blocks high, higher and more of
them when it storms. Near land there are only small ones, half a block high, and on rivers, ponds and
on shore none at all. A wave is made of blocks and moves as blocks would: it is here, and then it is
one block further on. It rises, runs for a while, and breaks in spray.

- **Boats and rafts** go up the front of a wave and down its back, rowed or empty.
- **Swimmers** are carried over the top. Who dives stays under them.
- **Ships built with [Tidewright](../tidewright)** rise and fall with the waves near them. Waves
  break on their hulls, so none runs through a cabin.
- All waves run the same way, another way each day. Warm and cold seas have colours of their own.
- `/waves off` takes them from your own sight, `/waves on` brings them back.

Nothing in the world changes: the waves stand on the water, no block is ever placed, and nothing on
land gets wet.

## For server owners

`plugins/groundswell/config.toml` sets how high the waves are in each weather, how many there are,
how far from land they begin, how far round a player they are, and whether they lift boats and
swimmers. There are only waves near players, 36 for each player at sea (56 in a thunderstorm), which
players close to each other share. Fewer (`waves`, `storm`) are easier on phones.

Bedrock players see the waves at their right size, and boats somebody rows ride them, from the Flint
that has "models at any size on Bedrock" on. On an older one the waves are small there.

## How it works

- `tools/groundswell/gen.py` draws the pieces of the waves (five sizes, each a short wave or the
  left end, middle and right end of a long one) and writes `assets/shapes.txt`, which tells the
  plugin how high each is where. Run it after a change, and never edit `assets/` by hand.
- A piece is one item display with a model: 12 by 12 blocks, drawn at a quarter of its size, as the
  game draws no larger models. A step is one teleport, so a sea of waves costs little.
- `coast.rs` reads the sea's surface round players in squares of 4 by 4 blocks and works out how
  far each is from land. `roll.rs` holds what one wave does. A wave that would come upon land is gone
  before.
- The water does not rise, so `ride.rs` gives what floats the speed that keeps it on top of the
  wave, every three ticks. A boat somebody rows is moved by their own game, which is told that speed.
- Ships hear `groundswell:lift` with `<structure id> <blocks>`.

Test: `tools/groundswell_bot.py`.
