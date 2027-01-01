# Skywright

Build a ship out of blocks, fill its envelope with hot air, and fly it. Or put it on wheels
and drive it. It works for Java and Bedrock players, with nothing to install on their side.

Skywright is an original plugin with its own parts, rules and pictures. It works on its
own. With the [Create](../create) plugin beside it, Create's shafts can wind its
mainsprings.

It needs a Flint server with plugin API 0.115.

## A first ship

1. Build a deck and put a **helm** on it. You stand in front of its wheel and the ship's
   bow is on the far side.
2. Put an **ember box** on the deck and an envelope of **sailcloth** over it, closed at the
   sides and top and open underneath. Hold it up with fences.
3. Add an **airscrew** or two along the ship and a **clatter engine** to turn them.
4. Use coal on the ember box and the engine, then use the helm. It tells you the ship's
   weight and lift, and casts off.

Everything that touches the helm's ship side to side comes along, up to 1280 blocks and 48
blocks from the helm. Natural ground (dirt, stone, sand, leaves and so on) stays. If the
ship touches a building, put **chocks** between them.

## Flying

| Key | Does |
|---|---|
| Forward, back | Drive ahead or astern |
| Left, right | Turn |
| Jump | Climb |
| Sprint | Sink |
| Sneak | Let go of the helm |
| Use the helm, or swap hands | Menu: dock, rename |

With [Tempest](../tempest) beside it, a wind from behind makes her faster and one from ahead slower, by about a fifth in
the worst storm. While somebody is at the helm a storm also pushes her sideways, off her course, the more the lighter she is:
point her into the wind to hold your place. A ship that hovers by herself stays where she is, and so do the winds of fair
weather let her be.

With no key held the ship keeps its height. `/ship dock` also puts it down, square to the
world, at the nearest place it fits. Chests keep their contents throughout.

## On wheels

A ship with **road wheels** drives on land, whether or not she can fly. Put the wheels at her
very bottom with their faces out to her sides, a deck and a helm on top, and a clatter engine
or a mainspring to turn them. Use the helm to cast off; it tells you what the wheels carry.

- Forward and back drive her, up to 9 blocks a second. Back also brakes.
- She climbs steps one block high and rolls down again. Two blocks stop her.
- Each wheel carries the weight of 30 plank blocks. With more on them she is slower.
- Water does not carry her: she sinks to the bottom and drives on there.
- An airship with wheels can taxi. Jump lifts her off.
- Telegraphs, harbour bells and lookouts work for carts too.

You can walk about on deck while she flies: let go of the helm or a bench, or just stand there
when she casts off. Full blocks, slabs, stairs, fences and chests carry you and stop you, and you can jump. When
she turns, you turn round with her but keep looking the same way. Step over the edge and you
fall.

Ships in the air survive a restart, and so do their crews' seats. If the server crashes
right after a ship cast off or docked, before the world was saved, she is put back where she
was, or back in the air if the world no longer holds her.

## Parts

| Part | What it does |
|---|---|
| Helm | The pilot's seat. One to a ship |
| Crew Bench | A seat for one more |
| Sailcloth | Light and airtight |
| Ember Box | Heats up to 150 blocks of air trapped above it. Each lifts the weight of a plank block |
| Buoystone | Lifts the weight of 8 plank blocks, without fuel |
| Airscrew | Drives the ship along the line it points. Pointing across, it helps her turn; upright, it lifts. In the air its blades spin, faster the harder it works |
| Clatter Engine | Burns fuel to turn up to 4 airscrews at full power |
| Mainspring | The same without fuel, for ten minutes, once a shaft has wound it |
| Road Wheel | Carries the weight of 30 plank blocks and drives the ship on land. An engine or a spring turns 8 of them |
| Fin | Makes a moving ship turn faster |
| Chock | Marks where the ship ends |
| Order Telegraph | Holds the ship's speed with nobody at the helm: stop, slow, half, full or astern |
| Weatherglass | Holds the ship at a height you set |
| Harbour Lookout | Gives a redstone signal while a ship in the air is within 32 blocks, stronger the nearer she is |
| Harbour Bell | Docks the nearest ship in the air within 32 blocks, or else casts off the nearest docked one. Ring it by hand or with redstone |

Wool weighs 0.3, planks 1, stone 3 and metal 6. Coal, charcoal, blaze rods, lava, dried
kelp blocks, logs and planks burn.

## Ships that fly themselves

Put a telegraph and a weatherglass on a ship. Use them before she casts off, or from a seat
aboard; she then follows them whenever the pilot leaves those keys alone. She flies straight
the way her bow points, so aim her at the next harbour.

A harbour is a bell with a lookout beside it. Ring the bell to send her off. When she comes
within sight of the next harbour's lookout, it rings the bell there and she docks. A harbour
does not call back a ship that has just left it until she has been 40 blocks away. She needs
room to dock: if there is none she flies on.

Redstone sets the telegraph of a docked ship: 1 to 3 slow, 4 to 7 half, 8 to 11 full, 12 to
14 astern, 15 stop. When the signal ends the order stays.

## Ships of other plugins

A plugin can put a ship anywhere, block by block, and have her fly a round for ever. The
[Landmarks](../landmarks) airships are made this way. It publishes `skywright:cast_off`:

```
ship 0 120 95 -40
name The Morning Post
fuel 4800
go 120.5 95.5 -39.5 600
go 160.5 110.5 -80.5 0
```

- `ship`: the dimension's number (0 overworld, 1 the Nether, 2 the End) and the block of her
  helm. What hangs together with it goes along, as when a player casts off.
- `go`: where the middle of the helm goes next, and how many ticks it stops there. After the
  last place comes the first one again. She stops only where the ticks are more than 0.
- `fuel` (may be left out): furnace ticks for each of her fires. The round itself uses none;
  it is there for whoever takes her helm.

She climbs over what is in her way, and leaves a place out that she cannot reach. While
nobody is near she keeps to her timetable unseen. Whoever takes her helm has a ship like any
other from then on, and she no longer flies by herself. A second message for the same helm
replaces the ship that left from there.

## Commands and permissions

- `/ship info`, `/ship dock`, `/ship name <name>`, `/ship list` (operators), `/ship give`.
- For operators: `/ship ready <x> <y> <z> <name>` names the ship on that helm and fills her fires, and
  `/ship scrap <name>` takes all ships of a name away for good, in the air or docked.
- `skywright.fly` (everyone by default, needed to place or ring a harbour bell too) and `skywright.give` (level 2).

### Advancements

A tab of advancements goes with it: taking off, distance and height, docking, a crew, a cart.

## Limits for now

- On Bedrock, walking on a ship in the air was only tried with scripted players. They may slip a
  little when she starts, stops or turns.
- An airscrew's blades need open air in front of them: they go through whatever is there.
- Chests and machines cannot be used in the air. Dock first.
- Ships only fly where the world is loaded. One with nobody aboard waits when no player is
  near, and goes on when somebody is (ships of other plugins keep to their round).

## Winding mainsprings

Once a second Skywright asks Create by publishing `create:speed?` with `<dim> <x> <y> <z> <side>` for each
Create part beside a docked mainspring. Create answers `create:speed` with the same words and
the part's RPM on that side (0 if no shaft points there).

A new world on the same server begins without the ships of the old one. They come back if the old world does.

## Testing

`cargo test -p skywright` checks hulls and flight. `tools/skywright_bot.py` flies a ship on
a running server.

`testbench/airship.toml` is a ready ship to fly around, as a test for the plugin
[Test Bench](../testbench). `tools/skywright_look_bot.py` checks it.
