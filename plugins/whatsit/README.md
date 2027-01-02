# Whatsit

Look at a block and a line at the top of the screen says what it is. It works for Java and
Bedrock players alike, with nothing to install. The idea is that of the mods Waila, WTHIT and
Jade; no code or art of theirs is in here.

    Iron Ore | Stone Pickaxe ✘
    Wheat Crops | 57% grown
    Furnace | 40% smelted | Pickaxe ✔
    Train Station | Pickaxe ✔ | Create
    Cow | 10/10 ❤

- **Name**: every block of the game, of plugins and of ships, trains and other things that
  move in one piece, and water and lava. A block with a silverfish in it is not given away.
- **Tool** (in survival): green when what you hold will do, red when the block would drop
  nothing, grey when it only goes slowly by hand.
- **What it does**: growth of crops, smelting and brewing, honey, compost, cauldrons, cake,
  respawn anchors, redstone power, repeaters, comparators, note blocks, farmland, and what a
  spawner spawns. The bar fills with it.
- **Mobs**: name and health. Players, invisible mobs and bosses (which have a bar of their
  own) are left out.
- **Source**: the plugin a block or mob is from.

## Commands

| Command | Does |
|---|---|
| `/whatsit` | Your settings: on or off, where it stands, and what it says |
| `/whatsit on`, `/whatsit off` | Show it or not |
| `/whatsit top`, `/whatsit hotbar` | At the top of the screen, or above the hotbar |

Each player's settings are kept. The owner's are in `plugins/whatsit/config.toml`: how far it
reaches, how often it looks, what players start with, and other names for blocks and mobs.

## Limits

- Names are in English.
- Bedrock shows one bar at the top at a time. So for Bedrock players the line steps
  aside while they see the bar of a boss or a raid. Plugins have to say that they show one (the
  topic `bars:up`, see [`shared/bars`](../../shared/bars/src/lib.rs)); all of ours with bosses do. Other bars,
  such as a `/bossbar` of the owner's, it can hide; `/whatsit hotbar` avoids that.
- Above the hotbar it shares its place with other short messages, such as those of Skills
  and of Create's goggles.
- The server is not told what blocks are called, so names are made from their ids, with a
  table for those that differ (`src/names.rs`; a test holds it against our own plugins).
  Other plugins' blocks can be named in the config.

## Tests

`cargo test -p whatsit` (with `WHATSIT_LANG=<unpacked Bedrock pack>/texts/en_US.lang` it checks the
name of every plugin block), then `tools/whatsit_bot.py` (Java) and `tools/whatsit_bedrock.js` on
a running server. The Bedrock one with `bosses` at the end calls a boss of each plugin that has any.
