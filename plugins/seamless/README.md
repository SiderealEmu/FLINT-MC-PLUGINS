# Seamless

Blocks of one kind that stand side by side look like one piece, for players of both editions and with
nothing to install:

- **Glass**, also stained and tinted, is one clear pane: its small glints stay, its frame is gone.
- **Bookshelves** are one long shelf, with boards only at its ends.
- **Sandstone** and red sandstone have their rim only at the top.

Only the looks change. The world keeps its blocks, so the plugin can be taken out at any time, and
nothing runs while the server does: no events, no timers.

## How it works

`src/looks.rs` writes models for the game's own blocks. The edge of a face is a face by itself, whose
`cullface` names the side where a neighbour hides it. Java's game then leaves it out, and Flint tells
Bedrock's game to do the same (`block_culling` in its pack; that needs a Flint with the change named in
the pull request that brought this plugin). The models show parts of the game's own pictures and bring none.

## Good to know

- Bookshelves and sandstone connect with any solid block, not only with their own kind: a shelf has no
  board where it stands against a stone wall. A game without mods can only be told to look for "something solid".
- A glass pane has no frame round all of it: Java's game would also draw that inside the glass, between its blocks.
- Bedrock's players see these blocks as blocks of Flint's. A beacon's beam may keep its colour behind stained glass there.
- As items, the blocks look as ever.

## Tests

`cargo test -p seamless`, and `testbench/seamless.toml` for a look in the game (see Test Bench). Seen in the
real Java game; not yet on a Bedrock device.
