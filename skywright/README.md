# Skywright

Build a ship out of blocks, fill its envelope with hot air, and fly it. It works for Java
and Bedrock players, with nothing to install on their side.

Skywright is an original plugin with its own parts, rules and pictures. It works on its
own. With the [Create](../create) plugin beside it, Create's shafts can wind its
mainsprings.

It needs a Flint server with plugin API 0.24, the first with riding and held keys. A server
only loads plugins built for its own API version, so rebuild the others for it too.

## A first ship

1. Build a deck and put a **helm** on it. You stand in front of its wheel and the ship's
   bow is on the far side.
2. Put an **ember box** on the deck and an envelope of **sailcloth** over it, closed at the
   sides and top and open underneath. Hold it up with fences.
3. Add an **airscrew** or two along the ship and a **clatter engine** to turn them.
4. Use coal on the ember box and the engine, then use the helm. It tells you the ship's
   weight and lift, and casts off.

Everything that touches the helm's ship side to side comes along, up to 1024 blocks and 48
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

With no key held the ship keeps its height. `/ship dock` also puts it down, square to the
world, at the nearest place it fits. Chests keep their contents throughout.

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
| Fin | Makes a moving ship turn faster |
| Chock | Marks where the ship ends |

Wool weighs 0.3, planks 1, stone 3 and metal 6. Coal, charcoal, blaze rods, lava, dried
kelp blocks, logs and planks burn.

## Commands and permissions

- `/ship info`, `/ship dock`, `/ship name <name>`, `/ship list` (operators), `/ship give`.
- `skywright.fly` (everyone by default) and `skywright.give` (level 2).

## Limits for now

- A ship in the air is not solid. Crew need a seat, and nobody can walk on a moving deck.
- Bedrock cannot turn single blocks, so there a turning ship's blocks move to their right
  places but each stays square to the world.
- An airscrew's blades need open air in front of them: they go through whatever is there.
- Chests and machines cannot be used in the air. Dock first.

## Winding mainsprings

Once a second Skywright asks Create by publishing `create:speed?` with `<dim> <x> <y> <z> <side>` for each
Create part beside a docked mainspring. Create answers `create:speed` with the same words and
the part's RPM on that side (0 if no shaft points there).

## Testing

`cargo test -p skywright` checks hulls and flight. `tools/skywright_bot.py` flies a ship on
a running server.
