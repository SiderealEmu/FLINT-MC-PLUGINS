# Create port roadmap

The goal is all of Create: the same parts, the same numbers and the same gameplay, for
Java and Bedrock players with nothing installed. It is built in phases, each playable on
its own. Where Flint's plugin API cannot do something yet, the missing piece goes into
Flint first (see [API-GAPS.md](API-GAPS.md)).

## Phase 1: rotation and the first machines (done)

- The kinetic network, ported from Create's `RotationPropagator` and `KineticNetwork`:
  shafts, cogwheels and large cogwheels (2:1), encased shafts and cogwheels (andesite and
  brass), gearboxes, clutches, gearshifts, encased chain drives and adjustable chain
  gearshifts; fastest source wins; opposite sources, loops that disagree and anything above
  256 RPM break a part; stress capacity and impact with Create's default values; an
  overstressed network stops.
- Sources: hand crank (32 RPM, 256 SU), water wheel (8 RPM, 256 SU, driven by the fluid's
  real flow), large water wheel (4 RPM, 512 SU, its structure put down a tick later),
  creative motor (-256 to 256 RPM). Flywheels and vertical gearboxes too.
- Machines: millstone (all of Create's milling recipes, hopper in, container out), press
  (in-world pressing), encased fan (pushing and pulling entities, washing, smoking,
  blasting, haunting), drill, saw (fells whole trees; facing up it cuts items).
- Tools: wrench (turn a part, sneak to pick it up), engineer's goggles (speed and stress in
  the action bar), speedometer, stressometer.
- Materials and recipes: andesite alloy, andesite casing (alloy on a stripped log), sheets,
  wheat flour, dough, propeller, and every crafting recipe for these parts, generated from
  Create's own data.

## Phase 2: logistics

Done: the deployer (use and punch modes, placing, item application, tools, buckets, bone
meal, shears, mining with its tool) and the depot (deploying recipes, sand paper, the
press over it; sand paper in hand also polishes what the other hand holds when held for a moment, scrapes weathering and wax off copper, and wears out after eight uses), chutes (gravity and fans, containers, basins, depots, millstones), andesite
and brass funnels (collecting, extracting with the wrench, brass filters, redstone) and the
weighted ejector (Create's launch arc, target set by a form, items and players).

Mechanical belts: laid between two shafts in line (flat, 45° slopes or straight up) with
the belt item, up to 20 long; the whole belt turns as one part and its pulleys pass rotation
on; items dropped on it ride along at Create's speed (RPM / 480 blocks a tick), spaced a
block apart, and at the end go into another belt, a depot, chute, basin, millstone or a
funnel facing it, stop at a solid block, or fly off; players and mobs ride too; presses and
deployers above hold items and work on them, fans' air processes them; an empty hand takes
items off, a shaft on a segment adds a pulley; breaking a segment takes the belt apart.
Sideways belts between upright shafts (rotation only, as in Create) and belt casings
(andesite or brass per segment, taken off with the wrench; drawn the same until Flint has
see-through plugin blocks for belt models).

Item vaults (joining into cuboids up to 3 wide and 3x as long, 20 stacks a block) and the
mechanical arm (points picked with its item, range 5, Create's phases, speed and selection
modes, every arm target Create has except the jukebox, campfire and
packager, which wait on Flint APIs or later parts). Brass casing and the precision mechanism.

Belt funnels (taking passing items, stopping them when facing the flow, pushing items on,
reaching out over a flat belt with the wrench)
and andesite tunnels (one item of each stack to each side output). Brass tunnels: Create's
seven distribution modes, linked tunnels on parallel belts, side filters (set by the side
facing the player, since Flint does not say which face was clicked). Smart chutes (filter,
whole stacks, redstone lock) and slanted chutes (a chute beside a column over nothing hands
items down and across into it; Flint does not say which face was clicked, so the slant is
picked from the chutes around it).

Arms put discs into jukeboxes (and take them out) and food on lit campfires, and the
ejector's target is picked by sneak-clicking a block with the ejector in hand before it is
placed. Vanilla hoppers pointing into a depot, basin, chute, crafter, packager, deployer or
vault hand it an item every eight ticks. Arms work the same hung from a ceiling (Create's
ceiling arm differs only in looks). Still to do: dyeing belts.

## Phase 3: processing

Done (as cube blocks until Flint has see-through plugin blocks for the spinning models):

- Crushing wheels: pairs turning into each other make a crusher between them, with
  Create's speed, timing and throw direction; crushing falls back to milling recipes.
- Basin (9 item slots each way, two 1000 mB tanks each way, buckets of water, lava and
  milk), mechanical mixer (needs 30 RPM, Create's timing), and the press over a basin
  compacting and packing. Mixing, compacting, 2x2/3x3 packing and shapeless crafting are all
  generated from Create's and vanilla's data, with heat requirements.
- Blaze burner: catch a blaze in an empty burner, feed it fuel or a blaze cake; heat levels
  smouldering, fading, kindled and seething as in Create. Create's own smelting and blasting
  recipes.
- Zinc, brass, crushed ores, experience nuggets, the stone types and their materials.

Done since: the mechanical crafter (chains of any shape and size, vanilla and Create
crafting plus Create's mechanical crafting recipes, slot covers, redstone starts, arm, funnel
and chute input, output into the block it points at or onto a belt), sequenced assembly,
brass casing and its parts, and crafters' connected inputs (the wrench on the side between
two crafters). Zinc ore is in new land (veins of 12, eight a chunk, -63 to 70), and so are
patches of Create's stones with the vanilla stones of each pattern (`AllLayerPatterns`, one
patch in eighteen chunks; clusters of veins, as Flint has no layered-ore feature;
`tools/create_land_check.py` counts them in a normal world). Mud mixes from dirt, coarse dirt or rooted dirt and water.

## Phase 4: fluids

Done: fluid pipes (open ends draw and place water and lava source blocks), the mechanical
pump (Create's range of 16 and its transfer speed), fluid tanks (joined up to 3x3x32),
spouts filling items on depots and belts, item drains (an item coming in from the side,
off a belt or another drain, is emptied and goes on out of the far side), copper casing, Create's filling and
emptying recipes and the foods they make. Two pumps pushing different fluids into the
same pipes break the pipe where the flows meet, leaving cobblestone for water and lava
(limestone for honey, scoria for chocolate). A pipe pouring water onto lava makes
obsidian (cobblestone on flowing lava), and lava onto water makes stone. Fluid arrives through the pipes at once instead
of flowing along them, and the pump does not split its pressure over branches.

Also done: fluid valves, smart fluid pipes (fluid filter), encased fluid pipes (faces
opened and shut with the wrench), the hose pulley (Create's range of 128 and the endless
body of 10,000 water blocks).

The wrench gives a straight pipe a window (a glass pipe, a pipe like any other) and takes it
away again. Pipes draw from a full beehive or bee nest (250 mB of honey), a lava cauldron
and a full water cauldron. Still to do: honey and chocolate as fluid blocks in the world (needs fluids in the API, #10),
Potions are fluids of their kind and bottle (`create:potion#swiftness`,
splash and lingering too): bottles pour into tanks and drains, and spouts and a glass bottle
used on a tank fill them again. (Tank boilers are done: see the steam engine below.)

## Phase 5: contraptions

Built on Flint's moving structures (plugin API 0.23+). Done: the mechanical piston and
sticky piston (extension poles, Create's speed and range, pushing the line in front and what
is stuck to it, stopping at blocks in the way), linear, secondary and radial chassis (sticky
sides with slime, range form), super glue (two corners glue a box; sneak to remove), slime
and honey sticking, hanging blocks going along, the mechanical bearing (turns at speed * 3/10
degrees a tick, puts its blocks down turned the nearest quarter when its shaft stops), the
windmill bearing (sails and wool, one RPM per eight sails up to 16, 512 SU per RPM, started
by hand) and sails (dyed with dye, cleared with shears). Glue and chassis settings ride along.

Flint's structures are not solid: players walk through moving blocks. Mobs and players
standing on top of a moving piston load are carried with it. The rope pulley
(rope let out and wound in, the magnet picking up what it meets) and gantries (carriages
running along turning gantry shafts to the end of the line), the clockwork bearing (hour
and minute hands, three modes), seats, and the actors drills, saws (felling trees),
harvesters and ploughs, the elevator pulley (floors, calls, Create's speeding up and
slowing down), redstone contacts and minecart contraptions (the cart assembler sits under
a vanilla rail, since Flint has no plugin rails; sneaking with a wrench picks a loaded cart
up as a Minecart Contraption item, containers and all, and the item used on a rail puts it
back; minecart couplings tie two carts so each pulls the other along, and a wrench takes
them off; a coupled pair picked up by an assembler carries one load between them, turned
the way they line up). Moving deployers take what they hold along and place it where they
come to (rails take the shape of the rail behind, so a cart can lay its own way) are done too. So are the mechanical roller
(tunnel mode: it crushes what stands in the two blocks over the ground ahead and hurts what
is there) and portable storage and fluid interfaces (two facing each other trade with the
containers or tanks joined to the far one; a redstone signal keeps them apart). The roller
paves (plugin API 0.50): a block item used on it sets what it lays, an empty hand steps
through its modes (tunnel pave, straight fill, wide fill), and it takes the blocks from the
chests and barrels of its structure. A storage interface on a moving structure (a cart, a
train at a station) that comes to stand before a standing one lets the standing one reach the
structure's chests, barrels and item vaults, and hoppers feed storage interfaces. Item vaults and fluid tanks keep what they hold while they ride a structure and where it is put down (vaults used to spill, tanks to lose their fluid), and fluid interfaces reach a moving structure's tanks. A piston, pulley, gantry or cart whose
storage or fluid interface passes a standing one stops there while they trade, and goes on once nothing has gone across for three seconds. A redstone signal on a gantry shaft line powers the whole line: it carries no carriage then, and a carriage on it turns with the line through its pinion (a motor on the carriage's shaft drives the line, or the line drives the carriage's shaft). Contraption controls on a moving
structure switch with a click (plugin API 0.50). An actor's item
used on contraption controls sets which actors they stop (sneaking with an empty hand
clears it), and the setting goes along with the structure. Moving drills and saws hurt what
stands where they go, and they and ploughs throw it ahead (`throwEntity`). (Contraption controls are
done otherwise: used by hand they switch off, and a structure carrying them switched off
has its drills, saws, harvesters, ploughs and rollers stand idle.)

## Phase 6: trains

Done (first part): block-by-block track (straight, slopes, turns where pieces cross,
junctions), train stations (named, assembling and taking apart), small bogeys, train
controls, railway casing, driving while riding the train (Flint's held keys), schedules
(going round named stations, waiting, routing through junctions, backing up), Create's
speeds and acceleration, and actors working on trains. The whole train is one rigid
structure following its first and last bogey.

Done (second part): train signals (sections of track between signals; red while the next
section holds another train or the signal has a redstone signal, and scheduled trains wait
before a red one) and train observers (a signal while a train is over their track).

A train can be several carriages: blocks that hang together on their own one or two bogeys
are a carriage, each its own structure following the track a set distance from the first,
so they bend apart on turns (six or more earn the long train advancement). Bogeys are made as in Create: railway casing used on a
station's track, and the wrench switches a small bogey to a large one. Sneak-using track on one place and then another lays a
run between them (one piece of track each): straight one way, a corner, straight the
other way, climbing a block at a time on the straight parts (Create bends one smooth curve;
Flint has no curved shapes). A train going fast hurts and throws aside what stands on the track ahead, and a
train running into another stops dead with a bang, and both stay derailed until taken apart. A steam whistle aboard sounds while the driver sprints. Track into a nether portal runs on from the portal it leads to (learned from a player going through it first, as Flint has no portal search for plugins; Create asks the game's portal forcer), and trains go through with their carriages, cargo and riders, driven or on a schedule. Forward on the controls is the way their driver looks. Schedules wait for cargo too (`items coal > 32`, `items any < 1`, `fluids water > 8000`, `idle 5`
for cargo unchanged for 5 seconds), counting what the chests, barrels, vaults on every carriage
and tanks hold. Sliding doors (andesite, brass, copper, train and framed glass) and train and framed glass trapdoors open by hand and by redstone; on a train they open when it stops at a station and are locked while it moves (a click opens them on a standing one). With the Maps plugin on the server, its maps show every station and each train, where it is going or the station it waits at (Create's train map). Trains burn furnace fuel from the chests and barrels aboard while they run, which takes them to 40 blocks a second instead of 28 (20 on turns instead of 14). A schedule's stops can say what the
train waits for there, in brackets after the name: a delay, a redstone signal at the
station, a time of day, or players aboard (`Beta [10s redstone time 6000 riders 1]`). The train schedule item (four from a
sturdy sheet and paper) is written in the air (stations to go round, the wait at each) and
used on the station a train stands at, which sends it off.

## Equipment

Done: the potato cannon (Create's 23 kinds of ammunition with their damage, speed,
knockback, reload, splitting, fire, effects and planting) and the wand of symmetry (plane,
two planes, diagonal and three planes; mirrored placing and breaking within 50 blocks,
using blocks from the inventory in survival; the mirror lives on the wand). Stickers hold
the block on their face to a moving structure while powered.

Done too: diving gear (copper and netherite backtanks holding 900 air, filled by rotation
when set down at Create's rate; diving helmets breathing from them under water, netherite
ones in lava), the linked controller (six buttons bound to redstone link frequencies,
binding from a link), the list filter (18 items, whitelist or blacklist, on funnels,
tunnels, smart chutes, observers and switches), the extendo grip (3 more blocks of reach,
5 with two) and the clipboard (a checklist, and copying settings between funnels, chutes,
links, observers and switches), toolboxes (the swap-hands key takes from and puts back
into the nearest), schematics (quill, table, deploying turned or mirrored) and the
schematicannon (one block every 10 ticks from neighbouring containers, gunpowder as fuel).

The attribute filter is done too: whitelist (any or all) or blacklist of up to nine
attributes, each one way or the other: placeable, washable, smeltable, smokable, blastable,
hauntable, crushable, millable, pressable, holds fluid, does not stack, wearable, furnace
fuel, fire resistant, package, item tag, mod. (Attributes about one stack, such as
enchanted, renamed or damaged, need the whole stack, which filters are not given.)

Diving boots weigh their wearer down in water (0.05 a tick, a 0.5 push off the bottom when
jumping), as in Create.

The schematicannon's replace modes are done (`/create cannon x y z replace none|solid|any|empty`:
leave solid blocks, replace them with solid ones, or with anything; schematics keep no air,
so "empty" works as "any").

## Also

The nozzle on an encased fan pushes everything within the fan's reach away from it (or
pulls it in, when the fan sucks), as in Create.

Done: steam engines and fluid tank boilers (Create's size, water and heat levels, passive
heat, engines sharing a boiler, 16 to 64 RPM and 1024 SU per RPM of efficiency).

Done too: the rotation speed controller (set with a form), the sequenced gearshift (five
steps of turn by angle, turn for distance, delay, await and end, set with a form; Create's
timing), the turntable.

Sequenced assembly: Create's recipes (precision mechanism, sturdy sheet; the track waits for
trains) run through deployers, presses, spouts and saws on depots and belts, keeping the
step on the item (custom data, with Create's tooltip as lore) and rolling the weighted
result pool at the end.

Redstone: the redstone link (two-item frequencies, transmitter and receiver, 256 blocks),
the analog lever (with Create's 15-tick delay), the threshold switch (items or stacks, fluids in
buckets, filter, inverted) and the smart observer (blocks, belt items, inventories, tanks; a
6-tick pulse). The brass diodes give their signal from the front only (plugin API 0.42): the
pulse repeater, pulse extender and pulse timer (delays from 2 ticks to 30 minutes, set by
hand in ticks, seconds then minutes, or `/create delay`), the powered latch (set from the
back, reset from a side) and the powered toggle latch; rose quartz lamps light at a new
signal and put out the lamps joined to them, and a lit one gives off 15. Nixie tubes show the signal or a name tag's text along a row
(text displays on their fronts, dyed by row). Display links read a source (speed, stress,
fill level, item list, time on a clockwork bearing, nixie text, a depot's item, a train
station's timetable (each train calling there and when it is due), a boiler's status,
custom text)
and write it to display boards (joined boards, a line per row), nixie rows or signs. Still to
do here: more display sources. A link on a command block shows the best scores of the
objective named in its text (`ScoreboardDisplaySource`; operators can set the text with
`/create link <x> <y> <z> <objective>`).

The steam whistle blows on a heated boiler while powered (half-block pipe extensions lower
its pitch by semitones; the wrench sets its size); Flint has no way to play Create's own
whistle sound, so it plays a note block's flute, chime or didgeridoo at the pitch.

The wrench on an encased cogwheel's end takes that shaft out and puts it back. Still to do: the stone palettes' slabs,
stairs and walls (Flint has vanilla-style stairs and slabs since plugin API 0.51 and walls and
panes since 0.54, but a stair takes 80 of the 4096 plugin block states all plugins share, so 98
of them don't fit; on Java only four slabs, 16 fences and walls and four panes of all plugins
together can have a look of their own, and the palettes have 56 walls; tools/gen_palette.py
WITH_SLABS and WITH_STAIRS make slabs and stairs; the 84 palette cubes, windows and framed glass
are done), the ponder scenes as books, and the triggers of the
advancements listed below. Done here too: cuckoo
clocks (noon and dusk shows, the mysterious one's surprise), desk, peculiar and haunted
bells (soul spots where mobs can spawn; block light is worked out from the lights nearby,
without walls), placards, item hatches (a filter used on one sets what it lets in) and tree fertilizer. Copper
shingles and tiles (cut from copper ingots) weather through four stages at about vanilla's
pace; an axe scrapes a stage off or takes wax off, honeycomb waxes them. Their slabs and
stairs wait with the palettes'.

## Logistics (Create 6)

Done: cardboard and pulp, packages (up to nine stacks and an address; contents kept in the
plugin's database so stacks keep their data), the packager (redstone packs the container
behind it, sign address, unpacking packages put into it), package filters on funnels,
tunnels and chutes, stock links, the stock ticker (stock list, ordering a stack) and the
redstone requester. Chain conveyors (joined with chains up to 32 blocks, four chains each,
one chain item per 2.5 blocks; joined conveyors turn together) and package frogports
(catch packages addressed to them into the container below, send packages put into them;
packages take the shortest way to a matching frogport, or go round) are done too; packages
on chains show as item displays.

Postboxes (all sixteen colours) work with trains: a train stopping at a station takes on
what the postboxes within four blocks of it are sending, and leaves there the packages a
postbox at that station is addressed for (into the container under it, or kept for a
funnel). Packages a train carries drop where it is taken apart.

The repackager is done: orders of more than nine stacks go as the pieces of one order, and a
repackager waits for every piece in the container behind it, then puts them back together
(readdressed by its sign); single packages pass through readdressed. The stock ticker's
screen orders 1, 8, 16, a stack, 256 or 576 of an item.

The factory gauge is done in part: on a packager, it keeps a set amount of an item in that
packager's container, ordering the shortfall from its network (restocking), or, given a
recipe, ordering what that many crafts take; it counts what it ordered as on the way for 30
seconds. Gauges joined into a panel, and the panel's screen, wait; `/create gauge` sets one.
Table cloths (sixteen colours, andesite, brass and copper; full blocks, since Flint has no
thin shapes) and shops are done: a cloth set to sell an item for a price takes the price
from a buyer's hand into a container by the nearest stock ticker and sends the goods to the
ticker's address.

An empty hand on a shop's cloth puts its offer on a shopping list; the list handed to the
stock keeper (a mob seated by the ticker) or used on the ticker pays for everything on it
and sends the order. Packages used in the air are thrown (sneaking opens them); Flint does
not say how long the button was held, so every throw is a full one.

## Advancements

Create's 102 advancements are a tab of their own in the advancement screen (data pack files
the plugin brings; each is granted by the plugin). Earned now: the root on joining; those
for having an item (alloys, casings, cardboard, sheets, tracks and the rest Create counts);
placing a fan, pump, deployer, crafter, crushing wheel, water wheel or speed controller;
connecting a belt; the press, compacting, the mixer, the millstone, fan processing and the
saw at work; funnels, chutes and arms moving items (an arm feeding a burner, playing a
jukebox, with ten outputs); spouts and drains; windmills (and the strongest), clockwork
bearings, trains; packagers, frogports, factory gauges, shops and stock keepers; steam
engines (and the fullest boiler), whistles, haunted bells, display links, linked
controllers, cuckoo clocks at bedtime, diving in water and lava, goggles with a wrench,
two extendo grips and full cardboard armour; super glue, contraptions carrying drills,
saws, harvesters, ploughs or rollers, a pipe drawing water, the hose pulley (and an endless
lava pool: lava counts as bottomless, as Create's tag has it), a launch of over 30 blocks,
crushing wheels at full speed, a rope pulley 200 blocks down, a crafter under 5 RPM, a
stressometer reading full, a hand crank turned until hungry (turning it tires the player,
as Create's does), a water wheel turned by lava, twelve whistle pitches on one tank, two
belt funnels reaching for each other, giving a train a schedule and driving it past a red
signal. A machine gives it to the players within 16 blocks (Create gives it to whoever
placed it). Picked-up carts, long trains, train crashes (also backing into one), road kill, a
field trip of 5000 blocks, 1000 tracks from one press and a large cogwheel meshing a
small one, an item crossing a row of drains and two fluids meeting in pipes are given too, and so is Veggie Fireworks: potato cannon shots of two kinds
meeting in the air pop each other (the game's snowballs pass through each other, so the plugin looks
for shots that meet). Dimensional Commuter is given to riders on a train going through a portal. Not possible:
trimmed cardboard armour (Flint's smithing table trims only vanilla armour).

The cardboard sword hurts nothing but sends what it hits flying back; string used on a
cardboard block binds it. Rose quartz blocks and big and small rose quartz tiles are there.
The crafting blueprint hangs on a wall like an item frame: sneak-using it writes its recipe
(a 3x3 grid), using it crafts the recipe from the player's inventory, and a sneaking wrench
takes it down.

The creative crate hands out endless stacks of the item used on it and swallows whatever
goes in; the creative fluid tank pours out endless amounts of the fluid a bucket set it to
and takes in any fluid without filling. The creative blaze cake lights a blaze burner for
good, each further cake stepping it from kindled to seething to smouldering and round again.

A linked controller used on a lectern sets down there as a lectern controller. Using it puts
the player at its buttons: their movement keys press the buttons from the lectern, and they
stay put while they do (Flint has no input lock, so they are held in place). Using it again,
walking off or the lectern going stops it; sneak-using it takes the controller back.

The copper valve handle turns its shaft by a set angle per use (45° to start; `/create valve
<degrees>` sets -180 to 180, the value box), backwards when sneaking. Without sequence
contexts the angle is turned by time at 32 RPM rather than stopped exactly. A dye recolours a
handle (the sixteen dyed handles, crafted from any handle and a dye too).

Flint and steel lights an empty blaze burner without a blaze (the lit blaze burner): it heats
boilers and basins passively, soul sand or soil gives it a soul flame, and a shovel puts it
out (Flint has no call to wear the tool down). Fans now count blaze burners as catalysts: a
lit or smouldering burner smokes, a soul-flamed one haunts, a kindled or seething one blasts.

Train track is made as Create makes it: a stone, smooth stone or andesite slab gets two iron or
zinc nuggets from deployers and a press (sequenced assembly, through incomplete track). Red
sand paper is crafted from paper and red sand, Create's stones crush back into zinc, copper,
iron or gold bits, and washing weathers industrial iron blocks and windows.

Metal girders lie along the way they are placed; one used on a lying shaft encases it (the
girder-encased shaft), and a sneaking wrench takes it out again. Girders do not join up into
beams or reach out onto a shaft from the side, and brackets are not there (Flint draws no
second model over a part).

Deployers on a moving structure do what a standing deployer does at each new place they
reach: set blocks down, use tools, bone meal, buckets and shears, hit what stands there, and
in punch mode break the block ahead outright.

Cardboard armour (helmet, chestplate, leggings, boots) is made from cardboard; sneaking in
all four hides the player as a box. Flint gives plugins no say in what mobs target, so they
turn invisible instead of unseen, and the box shape and armour trims are not shown.
