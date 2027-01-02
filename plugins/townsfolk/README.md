# Townsfolk

Villages, made new: eighteen kinds, from a few houses round a well to cities with a town hall,
a market and guards at the gate. They stand on plains and in deserts, but also in jungles,
badlands and mushroom fields, afloat on the sea and deep below the ground. Java and Bedrock
players have nothing to install; the looks come with the resource pack the server sends.

It is an original design: no part of it comes from another mod or data pack.

## Before you start

- Villages are made where nobody has been yet. Chunks that exist stay as they are.
- They take the place of the game's own villages and of its pillager outposts. The setting
  `vanilla` brings the game's own back in between, `outposts = false` its one tower.
- Another plugin or data pack that writes the structure sets `minecraft:villages` or
  `minecraft:pillager_outposts` would clash with it. None of the plugins here does.
- The people are mobs of this plugin. Before you take it out, make a backup: a world does not
  know them without it.

## The kinds

| Kind | Id | Where | Sizes | |
|---|---|---|---|---|
| Oakstead | `oakstead` | Plains | hamlet, village, town, city | Timber frames, plaster and wheat as far as you can see |
| Timberfall | `timberfall` | Forests | hamlet, village, town, city | Log houses in a clearing, and always somebody sawing |
| Amberfield | `amberfield` | Dappled forest | hamlet, village, town, city | Harvest barns under red and golden poplars |
| Petalbrook | `petalbrook` | Cherry groves | hamlet, village, town, city | Curved roofs, paper walls and petals on the water |
| Longhall | `longhall` | Taiga | hamlet, village, town, city | Steep roofs down to the ground, and mead for everybody |
| Frosthold | `frosthold` | Snowy plains | hamlet, village, town, city | Blue roofs in the snow, and a fire in every house |
| Sunmarket | `sunmarket` | Desert | hamlet, village, town, city | White domes, shaded lanes, and everything has a price |
| Redgrass | `redgrass` | Savanna | hamlet, village, town, city | Round huts of red earth under roofs of straw |
| Claimstake | `claimstake` | Badlands | hamlet, village, town, city | A gold rush that never ended |
| Canopy | `canopy` | Jungle | hamlet, village, town, city | Bamboo houses on stilts, with ropes, birds and rain |
| Mirefoot | `mirefoot` | Swamps | hamlet, village, town, city | Boardwalks, frogs, and houses that never touch the water |
| Duskmere | `duskmere` | Dark forest | hamlet, village, town, city | Gables and candles where the sun does not reach |
| Palewatch | `palewatch` | Pale garden | hamlet, village, town | They keep their lamps burning and do not ask why you came |
| Capholm | `capholm` | Mushroom fields | hamlet, village, town, city | People moved into the mushrooms and never left |
| Saltquay | `saltquay` | Beaches | hamlet, village, town | Nets, gulls, and white walls with the sea right behind |
| Driftmoor | `driftmoor` | Afloat on the ocean | hamlet, village, town | A town that floats. Mind the gap |
| Highcairn | `highcairn` | Mountains and hills | hamlet, village, town | Stone houses where the wind has the last word |
| Deepdelve | `deepdelve` | About 45 blocks below the ground | village, town | Streets nobody above has heard of |

With Pangaea and Wildlands there, a hamlet or village is about 1,000 blocks away on average, a
town about 1,000, a city about 2,000, one afloat about 2,000 and one below the ground about
4,000. A kind whose land is rare, such as mushroom fields, is rarer. Below the ground, look
for the small house over the shaft.

On hills the streets climb gently, with stairs, and go round what is too steep. Where the land
falls away under a house it stands on posts. That takes a Flint that knows `flint:even_ground`
(December 2026); an older one lays the streets straight over the land.

Every kind but the floating and the underground one has a pillager camp in its own look.

## The people

- 108 looks: six for each kind of village. They work, trade, breed and sleep as the game's
  villagers do, and all that the game does to villagers works on them.
- They have names and trades ("Maud, farmer"). Bedrock shows it over the head one looks at;
  on Java it comes above the hotbar, or in Whatsit, if that plugin is there.
- They say something now and then when a player is near.
- With [Tempest](../tempest) they go home in heavy rain, thunder, hail, blizzards, sandstorms, gales and tornadoes, and with
  [Nightfall](../nightfall) before a red moon rises. They stay by their beds until it is over. So do the game's own villagers.
  Without Tempest the game's thunder sends them in. Somebody without a bed within 48 blocks stays out, and guards keep their
  watch. `shelter = false` in the config ends it.
- Besides the usual offers they sell a few things of their own village.
- A child of a village grows up as one of its people.
- Guards stand in the bigger villages. They go for monsters and leave players alone.
- Every village has a name, shown when a player walks in and, with the Maps plugin, on the
  map once somebody has found it.

## Commands

| Command | Who | |
|---|---|---|
| `/townsfolk` | everybody | The kinds of villages you have seen |
| `/townsfolk locate <kind> [size]` | operators | Where the nearest one is; `outpost` as the size finds its pillager camp |
| `/townsfolk reload` | operators | Reads the settings again |

Settings are in `config.toml` in the plugin's folder, with comments: how many villages there
are, how often each size and kind is picked, and switches for names, talk, shelter, goods, titles and
map markers. Those under `[villages]` and `[kinds]` count from the next start of the server.

## For other plugins

- The people are `townsfolk:<code>_<look>` and the guards `townsfolk:grd_<look>`, not
  `minecraft:villager`: something that spares villagers should spare `townsfolk:` too.
- `townsfolk:afloat` and `townsfolk:below` are structure sets that are always there while the
  plugin runs, so others may keep off them. Landmarks and Fathoms do. These two keep off
  `landmarks:large` and `landmarks:colossal`, so those must not keep off them.
- Structure tags `#townsfolk:<kind>` hold all sizes of a kind.
- Advancements `townsfolk:found/<kind>` are given to who walks into a village of that kind.

## Working on it

Houses, streets, looks and loot are drawn by `tools/townsfolk`; do not edit `data`, `assets`,
`src/files.rs`, `src/list.rs` or `src/folk_list.rs` by hand.

    python3 tools/townsfolk/gen.py                       # houses, streets, structures, loot
    python3 tools/townsfolk/folk.py [preview.png]        # people and guards
    python3 tools/townsfolk/check.py <vanilla reports and data>
    python3 tools/townsfolk/stand.py                     # nobody begins in a block, shut in or beside another
    cargo test -p townsfolk

`tools/townsfolk_bot.py` plays it on a real server; the top of the file says how. After a
change to the rules for the ground or the distances, count again on two seeds how far villages
are: strict rules make cities vanish.

A whole city with 170 people takes about 8 ms of a tick, nearly all of it the game's own
villager minds; the plugin itself takes 0.03 ms.
