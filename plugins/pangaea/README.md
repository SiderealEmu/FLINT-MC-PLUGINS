# Pangaea for Flint

Huge landscapes for the overworld: continents with real oceans between them, mountain ranges
that run for thousands of blocks up to nearly the top of the world, wide valleys, and rivers
that go on underneath the mountains. It is in the spirit of the Tectonic mod, but written from
scratch: none of its files or numbers are here. Java and Bedrock players see the same land,
with nothing to install.

Drop `pangaea.wasm` into the server's `plugins/` folder **before the world is made**, and
start the server. An existing world works too, but only new chunks get the new land, with
cliffs where it meets the old.

## What the land is like

- **Continents**, about 10 to 15 km across, and always land around the start.
- **Oceans** with up to 110 blocks of water, hills and trenches on the floor, and islands. A
  few islands lie far out in the widest seas. Ocean monuments stand on the deeper floor.
- **Mountain ranges** that wind across continents, with peaks up to y 290, foothills on both
  sides and gaps to pass through.
- **Rivers under mountains**: where a river meets a range, it goes on in a tunnel you can sail
  through. Far below, near the bottom of the world, run rivers of lava.
- **Plateaus** with steps of cliffs, **dunes** in deserts, **pillars of stone** in some jungles.

Caves, ores, structures and villages are vanilla's and go where they always went.

### Advancements

A tab of advancements goes with it: high mountains, an underground river, an ocean trench.

## With other world generation

Pangaea only changes the shape of the land. Which biome grows where still follows vanilla's
climate (temperature, vegetation, continents, erosion, weirdness, depth), with the same
meaning and range as always. So vanilla's biomes fit it, and so do those of a plugin or data
pack that goes by the same climate. It was tested together with the Wildlands biomes plugin,
and touches neither the Nether nor the End.

A data pack of the world's own that replaces the same files (`overworld/offset`, `continents`,
`erosion`, ...) wins over Pangaea.

## Settings

`plugins/pangaea/config.toml` is read when the server starts. Set it before the world is made.

| Setting | Default | What it does |
|---|---|---|
| `continent_size` | 9000 | How wide continents are, roughly, in blocks |
| `land` | 0.5 | How much of the world is land |
| `islands` | 1.0 | Islands in the oceans; 0 has none |
| `ocean_depth` | 1.0 | How deep the open sea goes; 0 is vanilla's |
| `range_spacing` | 9000 | How far apart mountain ranges run, in blocks |
| `range_width`, `mountain_height` | 1.0 | How wide and how high they are |
| `valley_size` | 2.5 | How wide hills, valleys and rivers are |
| `climate_size` | 1.3 | How large climate zones are; 1 is vanilla's |
| `underground_rivers`, `lava_rivers`, `plateaus`, `dunes`, `jungle_pillars` | true | Each kind of landscape on its own |

Taking the plugin away from a world made with it leaves the land as it is, and new chunks
become vanilla's. The server's log warns about that at the start.

## Good to know

- New chunks take about a quarter longer to make than vanilla's.
- Climate zones, oceans and structures are further apart than in vanilla, so `/locate` finds
  a rare biome less often within its range.

## Looking at the files

The plugin is a data pack made by code (`src/terrain.rs`). To see its files as JSON:

```sh
cargo run -p pangaea --example datapack -- <folder> [config.toml]
```

`cargo test -p pangaea` checks them; `tools/pangaea_bot.py` measures a world on a real server.
