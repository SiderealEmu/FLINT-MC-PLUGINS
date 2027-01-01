# Maps

A minimap on the screen in the game, a map that fills the screen, and a map of the world for
browsers, flat and in 3D.
It works for Java and Bedrock players, with nothing to install on their side.

Maps is an original plugin with its own drawing, icons and web page. It needs a Flint server
with plugin API 0.157 or newer.

## Setting it up

1. Put `maps.wasm` into the server's `plugins/` folder.
2. Give the web map an address in the server's `flint.toml` and restart the server:

   ```toml
   [plugins.web]
   maps = "0.0.0.0:8123"
   ```

3. Open `http://<the server's address>:8123`. Players on the internet need that port opened
   like the game's own.

Without an address there are only the maps in the game. `127.0.0.1:8123` keeps the page to the
machine itself, for a web server in front of it that adds HTTPS. Then set `public_url` in
`plugins/maps/config.toml`, so that `/map web` gives players the right link.

The page has no login: whoever can reach the address sees the whole map and the players on
it.

## The web map

- Flat and 3D views of the overworld, the Nether (under its roof) and the End, and a view of
  the overworld's caves.
- Drag to move, scroll or pinch to zoom, right-drag or two fingers to turn the 3D view. WASD
  or the arrow keys move too. A link keeps the place it was copied at.
- Day, night, or the light as it is in the game now, with torches and lava glowing.
- Players where they are, facing the way they face. Click one to follow them.
- Places and areas, with a search. Hover over the land for its block, height and biome.
- It keeps up by itself: a change in the world shows after some seconds.

The land that exists is drawn once when the plugin first starts, and from then on what
changes. New land is drawn as soon as players come to it, the nearest first; its 3D view
follows when there is time. Nothing is generated for the map.

## The map that fills the screen

`/map` opens it: the same land as on the web map, with the player's own waypoints, places,
areas and players on it. The player stands still while it is open, and their keys are the map's:

| | Java | Bedrock |
|---|---|---|
| Move | WASD, or the mouse; sprint is faster | Left stick or the walking buttons, or look about |
| Zoom | Wheel, or the number keys | The shoulder buttons, or tap a slot |
| Menu | Space, or a click | Jump, or hit |
| Close | Shift | Sneak |

What is under the cross in the middle has its name at the top. The menu puts a waypoint under
the cross, changes or removes the one that is there, lists all places to go to one, comes back to
the player, and shows the other worlds and the caves. Being hurt closes the map, and so does
stepping into another world.

It shows the land that is drawn already, and black where nobody has been. It needs the server's
resource packs, like the minimap. On Java it is up to 480 by 240 pixels of the interface: with a
small "GUI Scale" in a big window there is dark space around it. On Bedrock `/minimap settings`
has a bigger one for wide screens.

## The minimap

| | |
|---|---|
| Java and Bedrock, with the server's resource packs | On the screen, in a corner |
| Without the packs, or Bedrock on a Flint older than its pictures for Bedrock | A map to hold: `/minimap item` |

The packs come from the server by themselves when a player joins and says yes to them.

It shows the land around the player, other players, places and the player's own waypoints.
Under ground it shows the cave around them. `/minimap settings` opens a form for size,
corner, zoom, rotation and what is shown; each player has their own.

It turns with the player: ahead is always up, and the letters of the compass move along its
edge. Who wants north at the top instead picks that in the settings, or with `/minimap north`
(`/minimap rotate` turns it back on). `rotate` under `[minimap]` in the config says what
players have who chose nothing; `turning_ticks` how often it is drawn while someone looks around.

On Java the picture hangs on a boss bar, so real boss bars move down by one. Servers that do
not want this can turn it off for all with `enabled = false` under `[minimap]`. In the top
right corner it moves down while the game shows the icons of potion effects there. A server
cannot know how wide a player's window is, so in wide windows the minimap stands a little in
from the side.

On Bedrock the picture is a title that the server's pack draws in the corner. The game has one
title at a time: while another shows, such as the name of a biome, the minimap stands still.
It moves to the left while the game shows the icons of potion effects.

## Commands

| Command | Does | Permission |
|---|---|---|
| `/map` | The map that fills the screen | `maps.map` |
| `/map web` | The web map's address | `maps.map` |
| `/map hide`, `/map show` | Leave the web map and others' minimaps, or come back | `maps.hide` (all) |
| `/map marker add <name> [color] [icon]` | Put a place on everyone's maps | `maps.markers` (op 2) |
| `/map marker remove <name>`, `list` | | `maps.markers` |
| `/map area start <name> [color]`, `point`, `finish`, `cancel` | Draw an area by walking to its corners; two corners make a rectangle | `maps.markers` |
| `/map area remove <name>` | | `maps.markers` |
| `/map render [world or radius]` | Draw a world, or the land around you, again | `maps.render` (op 2) |
| `/map status`, `/map cancel` | How far the drawing is; stop drawing whole worlds | `maps.render` |
| `/minimap [on\|off]` | The minimap on the screen | `maps.minimap` |
| `/minimap rotate`, `/minimap north` | Turn it with you, or keep north at the top | `maps.minimap` |
| `/minimap settings`, `/minimap item` | Settings; a map to hold, and back again | `maps.minimap` |
| `/waypoint add <name> [color] [icon]`, `remove`, `list` | Marks only you see. `/wp` is short for it | `maps.waypoint` |

Colours: red, orange, yellow, lime, green, cyan, blue, purple, pink, brown, white, gray, or
`#rrggbb`. Icons: pin, house, star, flag, skull, portal, waystone, shop, sword, tower, mine,
dot.

Where a player last died is marked on their own minimap.

## Settings

`plugins/maps/config.toml` is written at the first start and explains each setting. After a
change: `/plugins reload`. The ones that matter most:

- `render.budget_ms` (6): how much of each 50 ms tick may go into drawing. A step that takes
  longer is made up for by drawing less in the next ticks. The files are written on another
  core, where the zoomed out tiles and the 3D view are made too, so neither holds up the game.
- `render.near_budget_ms` (15): the same while land near a player is missing on their minimap.
- `render.three_d` (on): the 3D view takes 1 to 3 MB for every 512 by 512 blocks, more than
  all the rest.
- `render.worlds`, `render.caves`: what is drawn.
- `web.players`, `web.hide_sneaking` and the like: who is seen.

The tiles are in `plugins/maps/web/tiles`. To draw everything afresh, stop the server and
delete that folder and `state.json`.

A new world on the same server gets new maps: the old tiles are deleted, and markers, areas and waypoints of the old world are set aside. If the old world comes back, so do they, and its map is drawn again.

## For other plugins

With [Waystones](../waystones) beside it, its stones are on the maps (`waystones` in the
config: `all`, `global` or `none`; private ones never).

Any plugin can put places and areas on the maps with a message:

```rust
server::publish("maps:marker", r#"{"id":"mill","name":"Old Mill","world":"overworld","x":10,"y":70,"z":-4,"icon":"house","color":"yellow"}"#);
server::publish("maps:area", r##"{"id":"town","name":"Town","world":"overworld","color":"#3d7de8","points":[[0,0],[80,0],[80,60]]}"##);
server::publish("maps:marker", r#"{"id":"mill","remove":true}"#);
```

`id` is the plugin's own; the same `id` again changes the place. `icon` is one of `/map marker add`'s; `storm` is there for [Tempest](../tempest), which shows its storms. An area with the
name `""` is drawn without one. With `"for":"<uuid>"` only that
player sees the marker, on their minimap, also from far away; the web map never shows it. The maps do not keep them
over a restart: they say `maps:ready` when they start, and that is the time to send them.

Who draws in the upper corners too can stand clear of the minimap: `maps:place` tells where a player's is, whenever it
moves, and everybody's after `maps:place?`. The crate `corner` (in `shared/`) reads it.

## How it is made

`src/scan.rs` finds what is seen in each column of a chunk, `tile.rs` and `mesh.rs` write
flat and 3D tiles, and `render.rs` decides what is drawn when. The page in `web/` colours
the tiles itself, so day, night and torchlight need no tiles of their own. `minimap.rs` draws
the small picture for the game and `full.rs` the one that fills the screen, with letters from
`assets/letters.bin` (made by `tools/letters.py` from those of [`panels`](../../shared/panels)).

`assets/blocks.txt` and `assets/biomes.txt` hold one or two average colours for each block
and the tints of each biome, and no pictures of the game. `tools/block_colors.py` makes them
from Mojang's client for a new game version.
