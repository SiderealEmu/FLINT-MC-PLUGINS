# What Create needs from Flint's plugin API

The Create port was meant to find the limits of Flint's plugin API. This is a record from December
2026, when the port began with API 0.15: nearly all of it has been added to Flint since. It is the list of what it ran into, how the port gets by for now, and what Flint would need
to add. The decision for this project is to add each missing piece to Flint itself, in
its own pull request on [FLINT-MC](https://github.com/SiderealEmu/FLINT-MC), and then
drop the workaround here.

Ordered by how much of Create each one holds back.

| # | Missing in the API | What it blocks in Create | Workaround in the port now |
|---|---|---|---|
| 1 | **Block models other than a full cube** (JSON-style models: elements, rotations, transparency) | Bare shafts, cogwheels, large cogwheels, belts, pipes, the hand crank, the press head, the millstone's shape, chutes, funnels, depots, almost every block | **Done in Flint (block models, `CustomBlock::model`)**: shafts and cogwheels are drawn with models of their own; the other parts are next |
| 2 | **Blocks with states**: an axis or facing, mirrored into each edition's block states, with rotated models | Every directional part | **Done in API 0.14**: `CustomBlock::turns(BlockTurn::...)`; each part is one block with an `axis` or `facing` state |
| 3 | **Per-face textures** (north, south, east, west separately) | Horizontal parts show their front on all four sides | **Mostly done in API 0.14**: a `front` picture for blocks that face; the other sides still share one |
| 4 | **Animated parts**: something that turns at a set speed on the client (Java display entities with interpolated rotation, Bedrock entity or block animations) | Seeing anything rotate at all; the press moving; fans spinning | **Done in Flint (`spawn_model`, `spin_model`)**: shafts and cogwheels spin at their speed near players |
| 5 | **Redstone power at a position** (`redstone_power(pos) -> u8`, vanilla's `getBestNeighborSignal`) | Clutch, gearshift, sequenced gearshift, speed controllers with redstone, contraption assembly, every redstone-driven Create part | **Done in API 0.15** (FLINT-MC#12): `server::redstone_power` |
| 6 | **Item entities' stacks** in the `entity` record (plugin item ids included), and a call to change one | Millstone and saw inputs, the press, the fan, belts, chutes, everything that handles loose items | **Done in API 0.15** (FLINT-MC#12): `entity.item` and `server::set_item_entity`. Whether an item is on the ground still comes from its SNBT |
| 7 | **Block hardness and tool data** (`block_info(state)`) | The drill and saw's breaking speed, which blocks they may break | **Done in Flint (`get_block_info`)**: hardness and the tool that digs a block. Create's drills and saws go by hardness only, as the port does |
| 8 | **Block-breaking progress for other players to see** (`destroyBlockProgress`) | The cracks drills and saws show | **Done in Flint (`show_cracks`)**: drills, saws and deployers show their cracks |
| 9 | **Container insertion and extraction rules** (`insert_item(pos, stack) -> leftover`, `extract_item`), and plugin blocks that are containers hoppers can feed | Millstone, depots, basins, vaults, funnels, chutes and every hopper link | **Done in Flint (structure and block containers, insert and extract)**: millstones, depots, basins, vaults, funnels and chutes trade with any container |
| 10 | **Fluids**: a fluid's flow vector, placing and taking fluids of plugin blocks, fluid tanks | Water wheels (flow), pumps, pipes, tanks, spouts, basins, the item drain | **Done in Flint (`place_fluid`, fluid reads)** for water and lava; pumps, pipes, tanks, spouts, basins and drains carry any fluid. Honey and chocolate can't be fluid blocks in the world: Flint places only water and lava |
| 11 | **Entities of a plugin's own** with models (or moving block structures) | Contraptions (bearings, pistons, pulleys, gantries, minecart contraptions), trains, seats, the potato cannon | **Done in Flint (moving structures, `spawn_structure`)**: every contraption, trains, seats and potato cannon shots |
| 12 | **Ray casts** (`raycast(from, direction, range) -> hit block, face`) | Goggles overlay, the wrench's face, Create's "look at the part" displays | **Done in Flint (`raycast`)**; the port's own step walk finds the same block |
| 13 | **The face a block was placed against** in `on_block_place` | Create's placement rules (axis of the face clicked) | **Done in Flint**: `on_block_place` gives the face |
| 14 | **Worn looks of a plugin's own** for armour | Engineer's goggles look like a leather cap | **Done in Flint (`ArmourSpec::worn`)**: goggles, diving gear, backtanks and cardboard armour have looks of their own when worn |
| 15 | **Hiding a plugin block's item from the creative inventory** | The orientation variants clutter Bedrock's creative inventory | **Gone with #2** in API 0.14 |
| 16 | **Hunger and exhaustion** (`add_exhaustion`) | The hand crank drains hunger as you turn it | **Done in Flint (`add_exhaustion`)**: turning a crank tires the player |
| 17 | **Smithing, brewing and custom recipe types in the recipe book** | Sequenced assembly, mechanical crafting, the recipe viewer (JEI-like) | Sequenced assembly and mechanical crafting run in the plugin; their recipes show in the Compendium plugin |
| 18 | **Fire on entities** (`set_fire(entity, ticks)`) | Fan fire and lava set mobs alight | **Done in Flint (`set_on_fire`, `fire_ticks`)**: fans set mobs alight and put them out |
| 19 | **Wooden blocks that do not burn**: the wood material copies oak planks, fire included | Casings, cogwheels, fans, deployers: a fan blowing through fire burns itself | **Done in Flint (`CustomBlock::fireproof`)**: wooden parts are wood that never burns |
| 20 | **Block entity contents of vanilla blocks**: a campfire's cooking items, a jukebox's record | Mechanical arms putting food on campfires and records in jukeboxes | **Done in Flint (`container`, `set_container_slot`)**: arms feed campfires and jukeboxes |

## Order of the Flint pull requests

1. Redstone power (#5), item entity stacks (#6) and block hardness (#7): done in API 0.15.
   Next: break progress (#8) and ray casts (#12), small calls the server already has the
   answers to.
2. Block states and per-face textures (#2, #3, #15): done in API 0.14. Still open: the
   placed face (#13).
3. Block models (#1): JSON-style models for both editions (Java: the note-block carrier
   state's model in the pack; Bedrock: geometry in the resource pack).
4. Animated parts (#4): a way to have a model turn continuously, at a speed the server
   sets (Java: item displays with interpolation; Bedrock: an entity with an animation).
5. Containers and fluids (#9, #10).
6. Plugin entities and moving structures (#11): contraptions and trains.
