# Tidewright

Boats and submarines that players build out of blocks, for [Flint](https://github.com/SiderealEmu/FLINT-MC).
On its own it has oars and sails. With this repository's [`create`](../create) beside it,
Create's shafts turn ship's screws, and the engine room goes to sea with you.

## Building a ship

1. Build a hull and put a **Ship's Wheel** in it. The bow is on the far side of the wheel.
   Everything that hangs together with the wheel, side to side, is the ship: up to 2000 blocks, at
   most 48 blocks from the wheel. Land is left behind. **Bollards** are too: put them where the
   ship touches a pier.
2. Use the wheel. It says whether she floats, how deep she lies, what drives her, and what is
   missing. "Cast off" makes her a ship; whoever pressed it has the wheel.
3. You sit at the wheel while you have it. Forward and back drive her, left and right turn her,
   sneaking lets go of the wheel and stands you up where you are on deck. Use the wheel
   again to take it, and once more while you steer to dock her: she becomes blocks again, square
   to the world.

People stand and walk on her while she moves, on both editions. Doors, trapdoors, chests, barrels
and workbenches work at sea. She breaks lily pads, sea pickles and thin snow in her way and leaves
kelp and seagrass alone; ice, land and buildings stop her.

Bedrock players need a Flint with FLINT-MC pull request 107. On older ones they see a ship's blocks
sink one by one, though she floats on the server.

| Part | What it does |
|---|---|
| Oar | Rows, at the water line, while someone has the wheel (up to 8 count) |
| Canvas, also black, red and blue | A sail. Pulls best with the wind, which turns slowly and freshens in rain. With [Tempest](../tempest) it is the wind of that place: storms drive her hard, a calm hardly at all. Create's sails work too |
| Ship's Screw | Pushes as fast as its shaft turns it. The blades point out, the shaft goes into its back |
| Rudder | Turns her faster while she moves (up to 3 count) |
| Ballast Tank | Lets her dive (sprint) and rise (jump) |
| Bilge Pump | Clears water out of her, faster with an engine running |
| Pressure Plating | Holds the sea out down to 160 blocks |
| Deep Lamp | Lets the crew see under water |
| Echo Sounder | Shows how far the sea floor is, and makes creatures near her glow (Java) |

## Floating and flooding

A ship floats by what she pushes aside: her blocks, and the air in her. Wood is light, metal and
stone are heavy, but a closed iron hull floats well. The sea comes in over a side that is too low,
through a hole or an open hatch, and she gets heavier as it does. Air that cannot get out keeps
water out, so a hatch in the floor of a submarine makes a moon pool, and two doors an airlock.

Each block of the outer hull holds down to some depth: wood 18 blocks, stone 36, glass 40, copper
60, iron and brass 80, plating 160. Deeper than that it leaks, and the crew hears it.

## Create at sea

The shafts are measured when she casts off. What they had to spare, a screw takes: 8 SU for each
RPM. At sea the machines themselves stand still, and only the screws turn:

- Steam engines work on. They burn the fuel in their blaze burners while she is driven, and the
  crew puts in coal from the chests and barrels aboard. Fuel can also be used on a burner.
- Creative motors work on.
- Windmills, water wheels and hand cranks only work in the harbour.

When she docks, everything is back with what it held, belts and what lies on them too. A belt has to
be aboard whole: one that is only partly on her comes apart as she casts off.

### Advancements

A tab of advancements goes with it: casting off, distance, sails and screws, and how deep a
submarine dives.

## For server owners

`/vessel` says how the ship you are on is doing. `/vessel dock`, `/vessel name <name>`,
`/vessel list` (operators) and `/vessel give` (a set of parts).

| Permission | Who has it | What for |
|---|---|---|
| `tidewright.sail` | everyone | Cast off, steer and dock |
| `tidewright.give` | operators | `/vessel give` |

Ships are saved with the world. One that nobody is near lies still. Players who leave aboard a
ship come back aboard.

## Waves

With [Groundswell](../groundswell) installed, ships rise and fall with the waves near them. One that has
dived does not feel them. In a trough the still sea of the world stands over her rim, and does not run in.

## How it works

A ship is one of Flint's moving structures, made solid. The world's water does not make way for
it, so everybody near is shown air wherever a dry room of the ship is at that moment, and who is
in one can breathe. Mobs and dropped items aboard still feel the water. `src/hull.rs` works out
rooms and how water gets in, `src/sea.rs` how she floats and moves; both are plain Rust with tests.
`plugins/create/src/guest.rs` describes the messages by which Create hands over its machines.

## Holes, and ships with a crew

Powderkeg says with `powderkeg:hull` what its guns hit. A shot breaks planks (metal holds), the sea comes in through the holes bit by bit, and a ship that
is full goes down, wood or not. Planks used on the hull beside a hole close it. `minecraft:light` stands where a block was.

Other plugins can have ships that sail by themselves ([Broadside](../broadside) does):

| Message | What it does |
|---|---|
| `tidewright:launch` `<structure> <name>` | Takes over a structure with a wheel in it as a ship that is under way |
| `tidewright:steer` `<structure> <throttle> <turn>` | What her crew does at the wheel, each from -1 to 1. It counts for three seconds; meanwhile sails pull and pumps work without a pilot. Whoever takes the wheel comes first |
| `tidewright:mend` `<structure>` | Her crew closes the hole nearest to the wheel |
| `tidewright:scuttle` `<structure>` | Takes her out of the world, and out of what is saved |

The question `ship` with `<structure>` is answered with `{"name","water","holes","sunk","pilot","awake"}`: `water` from 0 to 1, `sunk` in blocks.

For quests it publishes `saga:did` with `<player uuid> <what> <amount>`: `tidewright:cast_off`,
`tidewright:sailed`, `tidewright:dived` and `tidewright:docked`.

The pictures are ours (`tools/gen_tidewright_textures.py`). `tools/tidewright_bot.py` rows a
boat, dives a submarine, runs a steamer and carries a belt over a restart on a real server;
`tools/tidewright_bedrock.js` sails a submarine as a Bedrock player.
