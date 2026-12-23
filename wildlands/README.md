# Wildlands for Flint

94 new biomes for the overworld, made of vanilla blocks only. Java and Bedrock players see
them alike, with nothing to install.

It is in the spirit of the Terralith data pack, but written from scratch: Terralith's
licence does not allow its files to be reused, so none of them, and none of its biomes'
names, numbers or structures, are here.

Drop `wildlands.wasm` into the server's `plugins/` folder and restart. New land has the new
biomes, among vanilla's own, which all stay. **Land that was made before stays as it is**, so
in a world you have played in there is a hard edge where old land meets new. A new world is
best.

## The biomes

| Where | Biomes |
|---|---|
| Snow | Frostbloom Meadow, Snowy Birchwood, Winterberry Forest, Frozen Steppe, Snowy Pinewood, Glacier, Snowy Cherry Grove, Frozen Marsh |
| Cool land | Steppe, Heather Moor, Golden Grove, Mossy Boulderwood, Wildflower Prairie, Mixed Woodland, Redwood Forest, Fernwood |
| Mild land | Lavender Fields, Maple Forest, Gloomwood, Prairie, Silver Birch Dell, Ancient Oakwood, Blossom Orchard, Bluebell Wood |
| Warm land | Chaparral, Olive Grove, Golden Savanna, Baobab Savanna, Rainforest, Azalea Thicket, Flowering Jungle |
| Deserts | Red Desert, Dune Sea, Scrub Desert, Palm Oasis, Salt Flats, Cactus Garden, Rocky Desert |
| Highlands | Geyser Basin, Alpine Meadow, Highland Pines, Amethyst Heights, Birch Heights, Lilac Heights, Floating Isles, Jungle Highlands, Basalt Plateau, and the White, Painted, Ashen and Blooming Mesas |
| Hills and mountains | Frostspire, Granite, Pine and Mossy Crags, Chalk Downs, Boulder Meadow, Karst Jungle, Sandstone Spires, Rocky Highlands, Alpine Pines, Wildflower and Volcanic Slopes, Glacial Spires, and the Granite, Emerald, Volcanic and Painted Peaks |
| Wetlands | Peat Bog, Orchid Swamp, Willow Bayou, Reed Fen, Mudflats |
| Coasts and seas | Pebble, Palm and Black Beach, Basalt Shore, Chalk Cliffs, Tropical and Volcanic Isle, Kelp Forest, Seagrass Meadows, Coral Gardens, Thermal Vents |
| Caves | Fungal, Crystal, Ember, Granite, Marble, Sandstone, Overgrown and Boneyard Caves, Glowing Grotto, Spider Den |

They have their own ground, plants, trees (maples, palms, redwoods, baobabs, willows) and
rock formations (arches, spires, hoodoos, basalt columns, hot spring terraces, islands in the
sky). Villages, strongholds, mineshafts and the game's other structures, its mobs and their
variants appear in them as in the vanilla biome each is most like.

`/wildlands` says which biome you are in and `/wildlands list` names them all.
`/locate biome wildlands:maple_forest` finds one (for operators). It looks 6400 blocks far, and
a few biomes may lie further away than that, as some of vanilla's do.

### Advancements

A tab of advancements goes with them: one for a first biome of each kind of land, for all of a kind,
and for all there are. Biomes that are switched off are not asked for.

## Settings

`plugins/wildlands/config.toml`, read when the server starts:

| Setting | What it does |
|---|---|
| `off` | Biomes you don't want, separated by commas. The vanilla biome most like it takes its place |
| `caves` | `false` leaves only vanilla's caves |
| `fathoms` | `false` keeps the sea biomes of [Fathoms](../fathoms) out of the world, where that plugin is installed |

The permission `wildlands.use` (everyone has it) is for the command.

## With other plugins and data packs

Wildlands says which biome lies where and what it looks like, and leaves the shape of the
land alone. It goes by the climate values the game itself uses, so it works together with
plugins that make larger continents and mountains, and with worlds made as large biomes or
amplified. Superflat and single-biome worlds stay what they are. A data pack that brings its
own overworld biomes takes the place of this plugin's.

## Limits

- Bedrock picks the colour of grass and leaves itself, from how warm and wet a biome is.
  Water has the biome's colour on both editions; on Java grass, leaves, sky and fog do too.
- The server must know the plugin to know its biomes. Take it out, and land made with it
  reads as plains; the blocks stay.

## Changing it

`src/list.rs` has every biome, one short entry each; `src/climate.rs` says where each lies.
`cargo test -p wildlands` checks that no two claim the same climate, that every biome has a
place and that every file one names is there. `build.rs` makes the files the plugin carries.
`cargo run -p wildlands --example pack -- <folder> <the game's data/minecraft folder>` writes
all of it as an ordinary data pack.
