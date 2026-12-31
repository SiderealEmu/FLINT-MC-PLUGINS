# Seamless

Blocks of one kind that stand side by side look like one piece, for players of both editions:

- **Glass**, also stained and tinted, is one clear pane: its small glints stay, and
  one frame goes round all of it. Java players see that frame with our companion mod; without it, the glass
  is clear and has no frame.
- **Bookshelves** are one long shelf, with boards only at its ends.
- **Sandstone** and red sandstone have their rim only at the top.

Only the looks change. The world keeps its blocks, so the plugin can be taken out at any time, and
nothing runs while the server does: no events, no timers.

## How it works

`src/looks.rs` writes models for the game's own blocks. The edge of a face is a face by itself, whose
`cullface` names the side where a neighbour hides it. Java's game then leaves it out, and Flint tells
Bedrock's game to do the same (`block_culling` in its pack; that needs a Flint with
[FLINT-MC PR 311](https://github.com/SiderealEmu/FLINT-MC/pull/311), which no API number shows). The models show parts of the game's own pictures and bring none.
The frame is in a list of its own in the models, `flint:edges`, which Flint and the companion mod read.

## Good to know

- Bookshelves and sandstone connect with any solid block, not only with their own kind: a shelf has no
  board where it stands against a stone wall. A game without mods can only be told to look for "something solid".
- The frame needs the companion mod on Java, as the game alone can look at one neighbour for each line, and a
  frame needs two: else lines would stand inside the glass, between its blocks. Sandstone and shelves need no mod.
- Bedrock's players see these blocks as blocks of Flint's. A beacon's beam may keep its colour behind stained glass there.
- As items, the blocks look as ever.

## Tests

`cargo test -p seamless`, and `testbench/seamless.toml` for a look in the game (see Test Bench). Seen in the
real Java game; not yet on a Bedrock device.
