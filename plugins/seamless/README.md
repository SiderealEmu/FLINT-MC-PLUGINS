# Seamless

Blocks of one kind that stand side by side look like one piece, for players of both editions:

- **Glass**, also stained and tinted, is one clear pane: its small glints stay, and
  one frame goes round all of it. Java players see that frame with our companion mod; without it, the glass
  is clear and has no frame.
- **Glass panes**, also stained, do the same, side by side and one above the other.
- **Bookshelves** are one long shelf, with boards only at its ends.
- **Sandstone** and red sandstone have their rim only at the top.
- **Iron, gold, diamond, netherite, lapis and quartz blocks**, **smooth stone** and the **polished** stones (granite,
  diorite, andesite, deepslate, tuff, blackstone, sulfur, cinnabar) have one rim round the whole wall.

`config.toml` in the plugin's folder switches each of these off, leaves single blocks as they are, and adds other
full blocks (`[[join]]`). It counts from the next start of the server.

Only the looks change. The world keeps its blocks, so the plugin can be taken out at any time, and
nothing runs while the server does: no events, no timers.

## How it works

`src/looks.rs` writes models for the game's own blocks, `src/panes.rs` those of panes. The edge of a face is a face by itself, whose
`cullface` names the side where a neighbour hides it. Java's game then leaves it out, and Flint tells
Bedrock's game to do the same (`block_culling` in its pack; that needs a Flint with
[FLINT-MC PR 311](https://github.com/SiderealEmu/FLINT-MC/pull/311), which no API number shows). The models show parts of the game's own pictures and bring none.
(Panes need a Flint with PR 313 too, and the companion mod from 0.23.1 on.)
The frame is in a list of its own in the models, `flint:edges`, which Flint and the companion mod read.

## Good to know

- All but glass and panes connect with any solid block, not only with their own kind: a shelf has no
  board where it stands against a stone wall. A game without mods can only be told to look for "something solid".
  So a single gold block set into a stone wall has no rim; where it stands free, it has all of it.
- The frame needs the companion mod on Java, as the game alone can look at one neighbour for each line, and a
  frame needs two: else lines would stand inside the glass, between its blocks. All other blocks need no mod, nor does
  the end of a pane that stands free.
- Bedrock's players see these blocks as blocks of Flint's. A beacon's beam may keep its colour behind stained glass there.
- As items, the blocks look as ever.

## Not in it

Of what connected-texture packs for Java can do, these are left out, since both editions should see the same: looks
that change by chance, by place or by biome, patterns over several blocks, edges that spill onto the next
block, and parts that glow (ores that glow would also help to find them).

## Tests

`cargo test -p seamless`, and `testbench/seamless.toml` for a look in the game (see Test Bench). Seen in the
real Java game; not yet on a Bedrock device.
