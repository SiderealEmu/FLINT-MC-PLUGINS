# Waystones for Flint

Fast travel between places you have found. It works like the Waystones mod that inspired
it, but it is written from scratch: that mod is All Rights Reserved, so none of its code or
art is here. Java and Bedrock players use it alike, with nothing to install.

Drop `waystones.wasm` into the server's `plugins/` folder and restart.

## Stones

| Block | What it does | Made from |
|---|---|---|
| **Waystone** (10 styles) | Touch it once to find it. From then on you can travel to it from any other waystone. The first one to build it (or to find a wild one) names it | A warp stone, 3 blocks of the style, 3 obsidian |
| **Sharestone** (16 colours) | Leads to every other sharestone of its colour, for everyone, with nothing to find first | A warp stone, a dye, smooth stone, obsidian |
| **Portstone** (plain, 16 colours) | One way out: the plain one opens your waystones, a coloured one the sharestones of its colour | Smooth stone, warp dust, an ender pearl, obsidian; add a dye |
| **Warp plate** | Stand on it to be sent where its shard leads. Mobs and dropped items use it too | Stone bricks, warp dust, a dormant shard |

Waystones also stand in the wild (about one in 625 new chunks, in all three dimensions)
and near the bell of villages in new chunks.

Taking your own stone down gives it back as an item that keeps its name, its settings and
everyone who knows it. Nobody else can break it, and explosions and pistons leave it alone.

**Settings:** sneak and use an empty hand on your stone. You can rename it, say who may come
(anyone who found it, only invited players, or everyone if you have
`waystones.global`), and take out what is in it.

**Arrivals:** sneak and use one of these on your stone, and everyone who arrives gets its
effect (five at most): feather (slow falling), sugar (speed), rabbit's foot (jump boost),
magma cream (fire resistance), turtle scute (resistance), ghast tear (regeneration), golden
carrot (night vision), pufferfish (water breathing), blaze powder (strength), glow berries
(glowing), milk (clears effects), cake (feeds), ink sac (blindness), cobweb (slowness),
poisonous potato (poison), wither rose (wither), fermented spider eye (weakness).

**Plates:** use a dormant shard on any stone or plate to tie the shard to it, then use the
shard on a plate. A plate holds five; its settings (use an empty hand on it) say whether
it takes the first, each in turn, a random one or lets you pick, and what redstone does.

## Items

| Item | What it does |
|---|---|
| **Warp stone** | Opens your waystones anywhere; 128 trips |
| **Warp scroll** | The same, once, for free |
| **Return scroll** | To the nearest waystone you know in this dimension |
| **Blank scroll** | Use it on a stone to make a **bound scroll** that leads there |
| **Portal scroll** | Opens a portal in front of you for five minutes; everyone may use it |
| **Tether feather** | Use it on another player to offer a tie; then each of you can go to the other. `/waystones untether` cuts your ties |
| **Memorial charm** | Carry it: where you die, it marks the place, and you can go back once for free |

An item takes a moment to work; moving or being hurt stops it, and it is not used up.

Mobs on your lead within ten blocks come along on every trip.

## Costs

Trips from stones, warp stones, portals and feathers cost one experience point for every
100 blocks, 27 at most, and 27 to another dimension. Scrolls, plates and global waystones
are free. All of it can be changed.

### Advancements

A tab of advancements goes with it: waystones found, and each way of travelling. What a player
found before there were any counts when they join.

## For the server's owner

Settings are in `plugins/waystones/config.toml`, each explained there: costs, who comes
along, how items work, wild and village waystones, protection. `/waystones reload` reads
them again.

| Command | What it does |
|---|---|
| `/waystones` (or `/ws`), `/waystones list` | The waystones you know (a list to travel from, with `waystones.anywhere`) |
| `/waystones go <name>` | Travel without a stone (`waystones.anywhere`) |
| `/waystones untether` | Cut your ties |
| `/waystones give <item> [player] [count]` | Any item of the plugin |
| `/waystones all`, `info [number]`, `remove <number>` | Everyone's stones |
| `/waystones reload` | Read the settings again |

| Permission | Lets you | Who has it unless you say otherwise |
|---|---|---|
| `waystones.use` | Travel | Everyone |
| `waystones.place` | Put up stones | Everyone |
| `waystones.anywhere` | Travel with the command | Operators, level 2 |
| `waystones.global` | Make a waystone global | Operators, level 2 |
| `waystones.admin` | Change, break and list everyone's stones | Operators, level 3 |
| `waystones.free` | Travel without paying | Operators, level 4 |

A new world on the same server begins without the stones of the old one. They come back if the old world does.

## For other plugins

Every waystone and sharestone that is not private is announced on the topic
`waystones:stone` when it is built, changed or gone, as JSON:

```json
{"id":3,"kind":"waystone","block":"waystones:waystone","name":"Home","dimension":"minecraft:overworld","x":0,"y":64,"z":9,"global":false,"gone":false}
```

Publish anything on `waystones:list` to have all of them announced again (a map can put
them on itself this way).

## What Flint's plugin API does not allow yet

- Plugin blocks are full cubes, so a warp plate is a block to stand on rather than a thin
  pad, and a stone is a pillar of two cubes.
- An item menu cannot take items in, so shards and arrival items are put in by using them
  on the stone.
- Neither edition's pack has been seen in a real game yet, only by scripted clients.

## Building and testing

`cargo test -p waystones` runs the parts that need no server. `tools/waystones_bot.py`
plays the plugin on a running Flint server as two Java players, and
`tools/waystones_bedrock.js` as a Bedrock player; see the top of each file.
`plugins/waystones/tools/gen_assets.py` draws every picture and model.
