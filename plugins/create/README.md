# Create for Flint

A port of the [Create](https://github.com/Creators-of-Create/Create) mod to Flint's plugin
API. It brings Create's rotational power to a Flint server: sources turn shafts and
cogwheels, the rotation carries through gearboxes, clutches and gearshifts, and machines
use it to mill, press, wash, smelt, dig and saw. Speeds and stress follow Create's own
rules and numbers, and the recipes come straight from Create's data.

It is not affiliated with the Create team. Create's code and data are MIT-licensed; its
textures are not, so this port draws its own.

## Playing

Get the parts with `/create give` (operators of level 2, or the permission `create.give`)
or craft them with Create's recipes, starting from **andesite alloy** (andesite and iron
nuggets) and **andesite casing** (use andesite alloy on a stripped log).

- **Sources:** the **hand crank** turns at 32 RPM while you use it (sneak to turn it the
  other way); the **water wheel** turns at 8 RPM in flowing water, and the **large water
  wheel** (three blocks across; water must flow past its rim, two blocks out) at 4 RPM with
  four times the stress capacity; the **creative motor** turns at any speed you set (use it
  to open its settings).
- **Carrying rotation:** **shafts**, **cogwheels** (side by side they mesh and reverse;
  a **large cogwheel** diagonal to a small one gears 2:1; as in Create, no cog goes right
  beside a large one in its plane, and a cog used on another cog goes where it meshes:
  beside a small one, on the diagonal of the other size, or across a large one's face),
  **encased shafts and
  cogwheels** (use andesite or brass casing on a shaft or cogwheel; sneak with a wrench to
  take the casing off), **gearboxes** (turn corners; the **vertical gearbox** item puts one
  down on its side), **flywheels**, **clutches** (redstone stops them),
  **gearshifts** (redstone reverses them), **encased chain drives** (a row of them turns
  together, even with their axes crossed) and **adjustable chain gearshifts** (a redstone
  signal slows the chain down into them, to half speed at full signal).
- **Stress:** every source adds stress units (SU) and every machine uses them, more the
  faster it turns. Too much use and the whole network stops (overstressed). Two sources
  turning against each other, or anything faster than 256 RPM, break a part.
- **Machines:** the **millstone** grinds what you throw on it or a hopper feeds it (use
  it with an empty hand to take the results, or put a chest under it); the **mechanical
  press** flattens items lying one block under it (iron ingots into sheets); the
  **encased fan** blows or pulls entities and processes items in its air (through water:
  washing; fire: smoking; lava: blasting; soul fire: haunting; mobs in it are set alight
  by fire and lava, blinded and slowed by soul fire, put out by water); the **mechanical
  drill** digs the block in front of it, cracks showing as it goes; the **mechanical saw**
  fells whole trees, and facing up cuts the items dropped on it. Create's wooden parts and
  casings are dug fastest with an axe and never catch fire.
- **Processing:** **crushing wheels** side by side, turning into each other, crush what
  falls between them (ores into crushed ores); a **basin** holds items and fluids (use it
  with a bucket, or with an empty hand to take its contents) for the **mechanical mixer**
  above it (30 RPM or faster) and the **press**, which compacts and packs over a basin;
  some recipes need heat from a **blaze burner** under the basin (catch a blaze with an
  empty burner, then feed it fuel, or a blaze cake to make it seethe).
- **Deployer:** it uses the item it holds two blocks ahead, like a player: it places
  blocks, applies items (alloy on a log makes casing), strips logs, tills, uses buckets,
  bone meal and shears. Use it with an item to swap what it holds; sneak with an empty hand
  to switch it to punch mode, where it hits mobs and mines blocks with its tool. Facing
  down over a **depot** it runs Create's deploying recipes on the depot's item, and sand
  paper polishes (rose quartz). Put items on a depot by hand or by dropping them on it; a
  press over a depot presses the item on it.
- **Chutes:** stacked, they carry items down from a container or what is dropped on them
  into the container, chute or open air below; an encased fan under or over the column
  blows the items up instead. Basins, depots and millstones take items from them too. A
  chute put beside a column, over nothing, slants down into the column's chute below.
- **Smart chutes:** chutes with a filter (use an item on one; an empty hand clears it). They
  take and pass on only that item, pull whole stacks from containers, and stop while
  powered by redstone.
- **Funnels** (andesite and brass): on a container, chute, basin or depot they put items
  thrown into them inside; use a wrench to make one extract instead, dropping what is
  behind it in front. Use an item on a brass funnel to filter by it (an empty hand clears
  it). Redstone stops a funnel.
- **Weighted ejector:** turned by a shaft, it throws what lands on it (items, or you) along
  Create's arc to a spot it is set to; use it with an empty hand to set how far ahead and
  how high. Items that land on a depot, chute or container go in.
- **What moves is seen to move:** a mechanical arm's joints and hand, a press's head, a mixer's whisk, a
  deployer's hand and an elevator's belt are drawn with models of this port's own, and the rubber of a running
  belt runs. Moving structures are solid: players and mobs stand on them and go along. Drills, saws,
  ploughs and rollers rest while they are pulled backwards (saws still fell trees).
- **Mechanical belts:** use the belt item on a shaft, then on another shaft in line with it
  (along the ground, up a 45° slope, or straight up, up to 20 blocks) to lay a belt. It turns
  with its shafts and carries what is dropped on it, and whoever stands on it, to its far
  end: into another belt, a depot, chute, basin, millstone or a funnel facing it, or off the
  end. A press or a deployer facing down two blocks above a belt holds each item under it
  and works on it; a fan's air over a belt processes what passes. Use an empty hand on a belt
  to take items off; use a shaft on it to add a pulley there, and andesite or brass casing to
  encase a segment (a wrench takes the casing off). Between two upright shafts a belt lies on
  its side: it carries the turn across but no items. A funnel standing on a belt
  takes items as they pass into what it is on (facing across the belt, or against the
  flow, where it stops them); one facing along the flow, or across it set to extract with
  the wrench, puts its inventory's items on the belt. An **andesite tunnel** on a belt hands
  one item of each stack passing under it to every belt, depot, chute, basin or funnel
  beside it. A **brass tunnel** takes each stack and shares it over its outputs (on along
  the belt and to each side), linking with brass tunnels on parallel belts beside it. Use it
  with an empty hand to choose split, forced split, round robin, forced round robin, prefer
  nearest, randomize or synchronize; use an item on it to filter the side facing you (sneak
  with an empty hand to clear that side).
- **Item vaults:** vault blocks side by side join into one store of 20 stacks per block, a
  square up to 3 wide and up to three times as long along the way they face. Funnels,
  chutes and belts fill and empty them; break one and the rest regroup.
- **Mechanical arm:** before placing it, right-click blocks with the arm item: the first
  click on a block makes it a place to take from, a second click a place to put into, and
  breaking it with the arm in hand forgets it. Place the arm within 5 blocks of its points
  and turn it with a cogwheel beside it; it carries items from its inputs to whichever
  output has room. It works with depots, ejectors, belts, basins, chutes, deployers,
  millstones, funnels, blaze burners, crushing wheels, saws facing up, composters and
  respawn anchors, as Create's does. Redstone stops it taking; use it with an empty hand
  to choose round robin, forced round robin or first target.
- **Fluids:** a turning **mechanical pump** pulls through the pipes behind it and pushes
  through the pipes in front of it, up to 16 blocks each way, at half its speed in
  millibuckets a tick. Pipes join to pipes, pumps, **fluid tanks**, basins, spouts and item
  drains beside them; a pipe that joins only one thing is open at its far end, where it
  draws source blocks of water or lava from the world or puts them down. Tank blocks join
  into tanks up to 3 wide and 32 high, 8 buckets a block. A **spout** fills the item on a
  depot or belt two blocks below it (buckets, glass bottles of honey, honeyed apples, sweet
  rolls, chocolate glazed berries, builder's tea, blaze cakes and the rest of Create's
  filling recipes); an **item drain** empties the items dropped on it into its tank (water,
  lava and milk buckets, honey bottles, builder's tea). Buckets pour into or fill from tanks,
  spouts and drains by hand. Copper casing comes from copper on a stripped log.
  A **fluid valve** is a straight pipe with a shaft across it: turning forwards opens it,
  turning back shuts it, and it stays as it is while the shaft stands still. A **smart
  fluid pipe** lets through only the fluid of the item last used on it (an empty hand lets
  anything through). Copper casing on a pipe encases it, open where it was joined; the
  wrench opens or shuts the face towards you. A **hose pulley** lowers its hose as it turns
  (raises it turning back) and, through the pipe on its left side, takes source blocks from
  the fluid under it, highest and furthest first, or puts them down; a body of water of
  10,000 blocks or more never runs dry.
- **Steam engines:** a steam engine on a fluid tank makes the tank a boiler, which takes all
  the water pumped into it. Its level is the least of its size (a level per 4 tank blocks),
  its water (a level per 10 mB a tick) and its heat (a level per blaze burner kindled under
  it, two seething; a smouldering burner, campfire, fire, magma or lava is passive heat, an
  eighth of an engine). Put a shaft two blocks out from the engine, across it: the engine
  turns it at 16 to 64 RPM with up to 16,384 SU. More engines than levels share the power.
- **Rotation speed controller:** fed through its shaft, it turns the large cogwheel lying
  on top of it (across its shaft) at the speed it is set to; use it to set the speed.
- **Sequenced gearshift:** passes the turn on only while its program runs. A redstone
  signal starts it once; use it with an empty hand to set up to five steps (turn by an
  angle, turn for a distance, wait some ticks, wait for a redstone pulse, end), each at
  forwards, back or double speed.
- **Turntable:** turned from below, it turns players, mobs and items standing on it.
- **Redstone link:** use an item on it for the first half of its frequency, or sneak for
  the second (the same item again clears it); sneak with an empty hand to switch between
  transmitter and receiver. Receivers give the strongest signal sent on their frequency
  within 256 blocks.
- **Analog lever:** use it to raise its strength by one, sneak to lower it; the new
  strength reaches its neighbours after 15 ticks.
- **Threshold switch:** watches the inventory or tank behind it and turns on at or above
  one amount, off at or below another (128 and 64 items at first); use it with an empty
  hand for its settings (amounts, items or stacks, inverted), or with an item to count
  only that item.
- **Smart observer:** gives a short pulse while what is behind it holds, carries (a belt)
  or is the item it filters (use an item on it; anything when unset).
- **Steam whistle:** on the side or top of a boiler's tank, it blows while it gets a
  redstone signal and the boiler has heat (a whistle alone counts as using the boiler).
  Use another whistle on it to add half a block of pipe above (up to six blocks), each
  half a semitone lower; the wrench changes its size (small, medium, large: an octave
  apart). Breaking it takes its pipe with it.
- **Nixie tube:** shows the redstone signal it gets ("00" to "15") on its front. Use a
  named name tag on one to spread the name along the row of tubes facing the same way,
  two letters each, read left to right; a signal brings the number back. A dye colours
  the whole row.
- **Mechanical piston:** put extension poles behind it (in line, as many as it should
  reach). Turned one way it pushes its head out, with the block in front and everything in a
  line behind that, plus whatever is stuck to those; turned the other way it pulls back in
  (a sticky piston brings the block on its head along). It moves a 512th of the speed in
  blocks a tick (at most about half a block) and stops at the end, at a block in the way, or
  when the shaft stops, putting everything down there.
- **Chassis:** a linear chassis takes along the blocks in a line off its ends (up to its
  range, 8 at first: use it with an empty hand to change it), but only off a sticky end
  unless it is pushed that way; use a slime ball on an end to make it sticky (again for both
  ends), and sneak with an empty hand to take the slime off. A radial chassis takes along the
  blocks round its sticky sides within its range. Chassis touching each other move together.
- **Super glue:** use it on one block and then on another to glue the box between; glued
  blocks move together. Sneak and use it inside a glued box to remove the glue. Slime and
  honey blocks stick to their neighbours too, and torches, ladders, buttons, rails and the
  like go along with the block they hang on.
- **Mechanical bearing:** driven from behind, it picks up what is on its face (the block
  there and what is glued, stuck or held by a chassis to it) and turns it, Create's speed
  times 3/10 degrees a tick; when the shaft stops it puts the blocks down turned the
  nearest quarter.
- **Windmill bearing:** use it with an empty hand to start or stop it (sneak to change the
  way it turns). It needs at least 8 sails (windmill sails, sail frames or wool) on its
  face and makes 1 RPM for every 8, up to 16, with 512 SU for each RPM. With
  [Tempest](../tempest) beside it that is its speed on a usual day: in a calm it makes half of it
  (never less than 1 RPM), in the worst storm half as much again. Dye a sail to
  colour it; shears take the canvas off.
- **Rope pulley:** turned one way it lets its rope down, the other it winds it in (a
  512th of the speed in blocks a tick). The magnet takes along the block under it and what
  is stuck to that; with nothing under it, the rope goes down until it meets something and
  picks it up. It stops at the top, at a block in the way, or when the shaft stops.
- **Gantry:** put a gantry carriage on a line of gantry shafts, facing away from them.
  When the shafts turn, the carriage runs along the line with what is on its face, until
  the line ends, something is in the way or the shafts stop.
- **Contraption actors:** drills and saws on a moving structure break what they run into
  (a saw fells the whole tree from a log), harvesters reap ripe crops and plant them
  again, and ploughs clear plants and turn dirt and grass into farmland. Moving
  structures pass through crops.
- **Clockwork bearing:** driven from behind, it turns what is on its face as an hour hand
  and what is on the hour hand's far end (not stuck to it) as a minute hand, to the time
  of day. Sneak-use it with an empty hand to change which hand shows what (hours first,
  minutes first, or a 24-hour hour hand).
- **Elevator pulley:** use it with an empty hand while its shaft turns to pick up the
  cabin hanging below it (use it again to put the cabin down). The cabin needs one
  redstone contact on a side; elevator contacts on the wall in front of that contact,
  facing the cabin, are its floors. A redstone signal on a floor's contact, or using it
  with an empty hand, calls the cabin there; it speeds up and slows down as Create's does,
  and the floor's contact pulses when it arrives.
- **Restarts:** pistons, pulleys, elevators and gantries that are on their way when the server stops
  go on from there when it is back, with all they carry. So do loaded minecarts and trains (with
  their schedule and fuel), and coupled carts stay coupled. That holds for a killed server too, where
  the world is a few minutes older than what Create has noted. (Until 0.1.27 the load of a cart was
  put down on the track, a train was taken apart where it was, couplings came off, and after a
  killed server a vault that had just set out could be empty. Until 0.1.26 the end of a piston's
  arm took the place of a block it pushed, a pulley's rope came down short or long, an elevator's
  cabin was put down between floors, and a gantry stood still.)
- **Minecart contraptions:** Flint has no rails of a plugin's own, so the cart assembler
  goes *under* a vanilla rail. What stands on the rail (and what is joined to it) rides a
  minecart that rolls over the assembler, turning as the cart turns, its drills and
  harvesters working. Under a regular rail the assembler picks up with a redstone signal
  and puts down without one; under a powered rail it does the same and speeds the cart on
  or brakes it; under a detector rail it loads an empty cart and unloads a full one; under
  an activator rail it only unloads, while powered. Use the assembler with an empty hand to
  choose how the structure turns.
- **Display link and board:** use a display link's item on a display board, a nixie tube
  or a sign, then place the link on the block to read. Every second (unless it has a
  redstone signal) it writes what it reads: a part's speed or stress, how full a container
  or tank is, the items in it, the time on a clockwork bearing, a nixie row's text, a
  depot's item, or text of your own. Use the link with an empty hand to choose what it
  shows and on which line. Display boards facing the same way join; each row is a line,
  four characters to a block.
- **Trains:** lay train track block by block (each piece runs the way it faces; pieces join
  ahead and behind, one block up or down for a slope, and the line turns where a piece meets
  one running across it). Put a train station beside the track, bogeys on the track and the
  train on them (glued, as any contraption) with train controls on it. Use the station
  with an empty hand to name it, put together the train standing there or take it apart,
  board it to drive (forward and back, jump to brake, left and right at junctions, sneak
  to get off), or give it a schedule of stations to go round, waiting at each. Trains reach
  28 blocks a second (14 on turns), gaining 3 a second each second; burning furnace fuel
  from the chests and barrels aboard (not vaults), one piece at a time while they run, they
  reach 40 (20 on turns), and a lava bucket leaves its bucket. They find their way through
  junctions and back up to a station behind them. Operators can do the same with
  `/create station <x> <y> <z> name|assemble|apart|drive|schedule <wait> <stations>|stop`.
  Forward is the way the driver at the controls looks (controls face their driver).
  **Through portals:** track laid into a nether portal runs on from the portal it leads to
  (the plugin learns which one when a player first goes through; the track piece on the
  far side is laid by itself). Trains, driven or on a schedule to a station in the other
  dimension, go through with their carriages, cargo and riders. Trains left with no
  player near wait until one comes back.
- **Train signals:** put one beside the track. It splits the line into sections and shows
  red while the section beyond it holds another train (or it has a redstone signal); a
  train on a schedule waits before a red signal. A **train observer** beside the track
  gives a signal while a train is over it.
- **Sticker:** while powered it sticks out and holds the block on its face, so the block
  moves with any structure the sticker is part of.
- **Potato cannon:** use it to fire the first ammunition in your inventory: potatoes,
  carrots, berries (in bursts), apples, melons, pies, cakes, fish and more, each with
  Create's damage, speed, knockback and reload. Potatoes and carrots plant themselves on
  farmland; baked potatoes and blaze cakes set targets alight; poisonous potatoes, glow
  berries and honeyed apples give their effect.
- **Wand of symmetry:** use it on a block to put a mirror beside that face (turned the way
  you face); while the wand is in your hotbar, blocks you place or break within 50 blocks
  of the mirror are placed or broken on its other sides too, turned as a mirror turns them
  (in survival each copy takes a block from your inventory). Use it in the air to turn the
  mirror off; sneak and use it in the air to choose one plane, two planes (straight or
  diagonal) or three. Operators: `/create mirror <0-4>`.
- **Diving gear:** wear a backtank as a chestplate and a diving helmet, and you breathe
  under water from the backtank's air (one unit a second; netherite gear also keeps you
  from burning in lava). You see the helmet from inside: a round window through the copper
  one, a wide one through netherite (an addition of ours; not in Create). Use a backtank on a block to set it down: driven from below it
  fills with air (900 at most), faster the faster it turns; break it to take it back with
  its air.
- **Linked controller:** use it on a redstone link, then press a button (forward, back,
  left, right, jump or sneak) to bind that button to the link's frequency. Use it in the
  air to turn it on: while you hold it, the buttons you press power the receivers on
  their frequencies. Operators: `/create controller bind <0-5> <x> <y> <z>`.
- **List filter:** use it in the air to open it: click your items to list them, click a
  listed one to take it off, click the paper to switch between whitelist and blacklist.
  Use it on a brass funnel, brass tunnel, smart chute, smart observer or threshold switch
  to filter by the list. Operators: `/create filter allow|deny <items>`.
- **Extendo grip:** hold it to reach 3 blocks further (5 with one in each hand).
- **Clipboard:** use it in the air to write a checklist of up to eight entries and tick
  them off. Sneak and use it on a brass funnel, smart chute, redstone link, smart observer
  or threshold switch to copy its settings, then use it on another of the same kind to
  paste them. Operators: `/create clipboard <entry>;<entry>...`.
- **Toolbox:** sixteen dyed boxes of nine slots; use one to open it, dye recolours it.
  Within 10 blocks, press the swap-hands key to pick a tool out of the nearest one, or
  sneak and press it to put the held item back.
- **Schematics:** use the schematic and quill on two corners (up to 32 blocks each way),
  then in the air to save the box under a name. With an empty schematic in hand, use the
  schematic table and pick a saved one to write it. Using a written schematic on a block
  sets it down there, turned the way you face; the wand of symmetry's mirror flips it.
  Load it into a schematicannon (gunpowder gives 400 shots each, an empty hand starts or
  pauses it, sneaking with an empty hand stops it and gives the schematic back): it places
  one block every half second from the containers beside it. Operators:
  `/create schematic save <name>` and `/create schematic write <name>`.
- **Cuckoo clock:** driven from behind, it keeps the time (`/create info` shows it) and
  puts on a show at noon and at dusk. The mysterious cuckoo clock's show ends with an
  explosion. Operators: `/create clock show <x> <y> <z>`.
- **Bells:** the desk bell gives a redstone pulse when rung. The peculiar bell turns into
  a haunted bell over soul fire (or in a haunting fan); ringing a haunted bell shows soul
  flames on the dark spots within 10 blocks where mobs can spawn, and holding one shows
  those within 3.
- **Placard:** use an item on it to put it up; using the same item again gives a redstone
  pulse (a list filter put up matches by its list). Hit it to take the item back.
- **Item hatch:** on a container, using it puts your held stack in; sneaking puts in
  everything outside your hotbar.
- **Tree fertilizer:** grows a sapling into a full tree at once (a big one where its kind
  has one).
- **Packages and the packager:** a packager faces away from the container behind it. A
  redstone pulse packs up to nine stacks from that container into one package, addressed
  by a sign on the packager (operators: `/create address <x> <y> <z> <address>`). The
  package goes into the belt, depot, chute or container in front, or waits there for a
  funnel to take it. A package put into a packager is unpacked into the container behind
  it. Use a package in the air to open it. Packages keep their items' names, enchantments
  and data. A **package filter** on a funnel, tunnel or smart chute lets through only
  packages to its address, and `*` works as a wildcard (operators:
  `/create packagefilter <address>`).
- **Stock links, stock ticker, redstone requester:** a stock link on a packager joins it to
  a network. Use a stock link, ticker or requester item on a placed stock link to tune it
  to that network before you put it down. The stock ticker lists everything in the
  network's containers; click an item to order a stack, sent to the ticker's address (a
  sign on it). A redstone requester sends its order on a redstone pulse: use it with an
  item to add that item to the order, or sneak with an empty hand to clear it. Operators:
  `/create network <x> <y> <z> <net>` and
  `/create requester <x> <y> <z> <item>*<count>,...`.
- **Windows and glass:** windows of every wood, ornate, industrial and weathered iron, and
  framed, horizontal, vertical and tiled glass; industrial and weathered iron blocks.
- **Stone palettes:** cut, polished cut, cut bricks, small bricks, layered and pillar
  blocks of granite, diorite, andesite, calcite, dripstone, deepslate, tuff, asurine,
  crimsite, limestone, ochrum, scorchia, scoria and veridium, from the stonecutter.
- **Redstone contact:** two facing each other both give a signal; one moving on a
  structure past another gives it a pulse.
- **Seats:** use one to sit down (sneak to get up). A mob that walks onto a seat sits
  too; use the seat to send it off. Dye recolours a seat.
- **Mechanical crafter:** crafters side by side, facing the same way and turned as cogs,
  each hold one item. A new crafter points at the crafter it was placed beside (the wrench
  turns where it points); items pass along the pointing to the last crafter, which crafts
  the grid they make (any crafting table recipe, or Create's bigger mechanical crafting
  ones such as the crushing wheel) and puts the result into what it points at. They start
  once every crafter holds an item or a slot cover, or on a redstone signal. An empty hand
  takes an item back; using one while they work throws the whole grid out. Items are put
  in through the front. A wrench on the side between two crafters joins their inputs, so
  what a funnel, belt or arm puts into one fills the first free slot of the group.
- **Sequenced assembly:** a golden sheet becomes a precision mechanism after five loops
  of a deployer adding a cogwheel, a large cogwheel and an iron nugget; powdered
  obsidian becomes a sturdy sheet after a spout fills it with lava and a press presses it
  twice. The steps run on depots and belts under the machines, in order; the item shows
  its progress and next step in its tooltip, and the end rolls Create's result pool
  (a precision mechanism most of the time, sometimes scrap).
- **Nuggets of experience** give 3 experience each when used (sneak for the whole stack).
- **Tools:** the **wrench** turns a part (sneak to pick it up); wear **engineer's goggles**
  to see a part's speed and its network's stress; the **speedometer** and
  **stressometer** show them to anyone who looks. Goggles, the copper and netherite diving
  gear and backtanks, and cardboard armour have looks of their own when worn
  (`tools/gen_worn.py`).
- `/create info` (or `/create info x y z`) describes a part, a basin, a burner or a depot.
- With the **Maps** plugin on the server, its maps show the train stations and each train,
  where it is going or the station it waits at.
- With the **Compendium** plugin on the server, its book shows how Create's machines make
  things: milling, crushing, pressing, fan washing and haunting, sawing, mixing, compacting,
  spouts, drains, deployers, sequenced assembly and mechanical crafters.

## Machines that another plugin builds

A plugin that puts buildings into the world can set Create's blocks in them. The server does
not tell a plugin what another one sets, so it says where they are with a message,
`create:adopt`. The [Landmarks](../landmarks) mills, clock tower and Ferris wheel run this way.

```
in 0
part 12 70 -4
glue 9 60 3 15 80 3
start 12 80 3
```

- `in`: the dimension's number (0 overworld, 1 the Nether, 2 the End). It comes first.
- `part`: a block of Create's that was just set there.
- `glue`: super glue over a box of blocks, so that a bearing takes them along.
- `start`: a windmill bearing there sets its sails going. Other bearings need no word: they
  turn when their shaft does.

Send it after the last block is set. A message with a line that makes no sense is left alone
as a whole.

Until 0.1.25 a server's restart lost the glue of whatever was turning or moving. Where the glue
of a built-in machine was, only its builder knows. So Create asks about each bearing from that
time with `create:glue_lost`, once a player is near, and the builder answers with `create:mend`:

```
in 0
bearing 12 80 3
glue 9 60 4 15 80 4
```

Without `glue` lines the bearing is left as it is for good; without any answer Create asks again.
Create puts the glue back once, and not where somebody has glued anew. Only Landmarks is asked.

## What is different from Create, for now

Shafts, cogwheels, large cogwheels, flywheels, water wheels and hand cranks have shapes
of their own, and turn at their speed while a player is near (a spinning model stands in
the block's place; the block's `turning` property says so). Valve handles stay cubes:
seventeen colours facing six ways would need more see-through block states than Flint
holds for all plugins together (182). The other parts are still cubes with a picture of the part
that turn the way Create's blocks do (`create:mechanical_drill[facing=up]`), and do not
visibly rotate yet. Each gap is listed in
[API-GAPS.md](API-GAPS.md), with the Flint feature that will fix it; the
[roadmap](ROADMAP.md) has the rest of Create.

## Code

- `kinetics.rs`: the rotation and stress rules (Create's `RotationPropagator` and
  `KineticNetwork`), with no server calls, tested with `cargo test`.
- `recipes.rs` and `data.rs`: processing recipes. `data.rs` is generated by
  `tools/gen_data.py` from Create's recipe files and vanilla's (from the server jar).
- `blocks.rs`, `content.rs`: block ids, orientations, items, blocks and recipes for Flint.
- `plugin.rs`, `machines.rs`, `world.rs`, `state.rs`: the plugin: events, the tick, the
  machines, reading the world, and saving parts in the plugin's database.
- Textures in `assets/` are drawn by `tools/gen_textures.py`.

## Machines to look at

`testbench/` holds 15 machines as tests for the plugin Test Bench (`plugins/testbench`), which gets them from
this plugin: a radial harvester, a tree farm, a windmill, a tunnel drill, a crane, an elevator, a train and more.
`tools/create_looks_bot.py` runs them all and checks that they work and leave nothing behind.

They are set up with commands for operators, where `~` counts from the block the player is in:
`/create adopt|glue|clear <x y z> <x y z>` (run the parts another plugin set there, glue the box, empty the box),
`belt <x y z> <x y z>`, `motor <x y z> <rpm>`, `start <x y z>` (windmill or elevator),
`arm <x y z> take|put <x y z> ...`, `burner <x y z> smouldering|kindled|seething` and `extract <x y z>` (a funnel).
