# Broadside

Ships with crews of their own out at sea, for [Flint](https://github.com/SiderealEmu/FLINT-MC). The navy and
traders sail there, and so does the Pale Fleet, whose sailors have been dead for a long time. They steer by themselves,
fight each other and players with muskets and cannons, and can be spoken to, helped, boarded, taken and sunk.

It needs [Tidewright](../tidewright), whose ships they are. With [Powderkeg](../powderkeg) the crews have its guns; without it
they have crossbows and no cannons. The crews keep their places on a moving deck from Flint c279e6ec (2026-12-25) on.

## The ships

| Ship | Side | What she is |
|---|---|---|
| Navy cutter | good | Small, quick, two cannons |
| Navy brig | good | Marines and a full broadside. Hunts the Pale Fleet |
| Trader | good | Has the most to sell, fights only to get away |
| Raider | bad | The usual black sail |
| Reaver | bad | A match for a brig |
| The Pale Lady | bad | The flagship, with the Pale Admiral aboard. Rare |

About every seven minutes one turns up near a player on the open sea, out at the edge of what they see; at night it is more often a black
one, and one time in five an enemy is on her heels. She goes away again when nobody has been near for a while. Nothing of a
ship is saved with the world until somebody has taken her.

**White sails** leave alone who leaves them alone. Use the captain to talk: news, wares for emeralds, and a navy ship sails with
you for ten minutes for six emeralds. An ensign of the Pale Fleet is worth ten emeralds and a signal rocket. The first blow
is forgiven, the second is not, and then the navy is against you for a while.

**Black sails** go for ships and for players at sea. Who comes aboard meets their blades. Peaceful difficulty keeps them all away.

**Sinking and taking.** Round shot makes holes, water comes in, and the crew mends and pumps as long as there is one. A ship that fills goes down,
and some of what she carried floats up. When the last of a crew falls, whoever takes the wheel has the ship: she is an ordinary
one of Tidewright's then, with her chests full. Planks used on the hull beside a hole mend it.

**Signal Rocket.** Used out at sea, it brings a navy ship that stays with you for five minutes.

## For server owners

`/broadside` (operators, `broadside.admin`) lists the ships at sea. `spawn <ship> [blocks]` and `battle [blocks]` put some ahead of you, `clear` takes all
away, `forgive` makes the navy forget, `reload` reads the settings again.

`plugins/broadside/config.toml`: how often ships turn up and how many there may be, switches for the good and the bad ones, how hard the crews hit and
how much they stand, and whether they shoot holes in players' ships. Nothing here breaks blocks of the world.

## Other plugins

- Tidewright: `tidewright:launch`, `steer`, `mend`, `scuttle` and the question `ship` (see its README).
- Powderkeg: the questions `shoot` and `fire`, and `powderkeg:hull`, which says who hit which ship.
- Says `saga:did` with `broadside:met`, `hailed`, `slain`, `beaten`, `sunk`, `aided`, `taken`, `ensign`, `escorted` and `admiral`, and brings
  Saga three quests and three jobs for the board (`data/quests.toml`).
- The names of ships go through Biome Titles, if it runs. Two look tests for the Test Bench.

## Files

- `src/ships.rs` reads the ships, `src/sail.rs` how they are steered, `src/hands.rs` what each of a crew does, `src/fleet.rs` who is
  against whom and what becomes of a ship, `src/talk.rs` the captain's screen, `src/loot.rs` the chests.
- `tools/broadside/ships.py` draws the ships, `crew.py` the shapes and movements of the crews, `items.py` the pictures. Run them again after a change.

## Tests

`cargo test -p broadside`, `tools/broadside_bot.py` (Java) and `tools/broadside_bedrock.js` on a running server.
