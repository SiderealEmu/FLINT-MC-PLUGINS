**This is a beta.** Expect bugs and missing features, and keep a backup of any world you use it on.

Official plugins for the [Flint](https://github.com/SiderealEmu/FLINT-MC) Minecraft server, for Java and Bedrock players in the same world. Players don't need to install anything.

## New since beta 3

**New plugins**

- **Threshold:** portals you look through. A Nether portal shows the Nether itself, and two doorways anywhere can be linked with a Threshold Key so that one leads straight into the other.
- **Broadside:** ships with crews of their own sail the sea, trade, and fight each other and you. Needs `tidewright`, and `powderkeg` for its guns.
- **Powderkeg:** muskets, cannons and other gunpowder weapons.
- **Caldera:** volcanoes in new land that sleep, tremble and erupt. The lava changes the land around them.
- **Tempest:** weather that is somewhere. Storms drift by, with hail, blizzards, sandstorms and, seldom, a tornado that tears up trees and houses (its settings can turn that off).
- **Seasons:** spring to winter, in the biomes that have them.
- **Homegrown:** 15 crops, 18 dishes, greenhouses, sprinklers, and crops that keep to their season.
- **Wilderkin:** 82 new animals, real and mythical, and more to do with them.
- **Gravestones:** a stone keeps your things where you die, for you alone.
- **Pastimes:** sit on chairs and logs, pet animals, knock on doors, high five.
- **Handiwork:** furnaces and workbenches with depth, that show what lies in them.
- **Torchlight:** torches light the way in your hand.
- **Farsight:** a spyglass with several strengths (sneak while you look), and a zoom in creative.
- **Earshot:** sounds know the walls around you: quieter behind them, from the doorway when they come through it, echoing in caves and halls. `/earshot` turns it off for you.
- **Cumulus:** clouds made of blocks in place of the game's flat ones. It is a trial, see below.

**Changed**

- **Saga:** the people of the Hearth fight monsters that come near. Its houses are built from what the players bring. Whoever dies in the middle of a quest is led back. The new plugins have quests.
- **Maps:** `/map` opens a map that fills the screen, with waypoints.
- **Groundswell:** waves reach to the horizon, follow the wind and have white tops.
- **Daybreak:** every water has a colour and a fogginess of its own, leaves and plants move in the wind, and lava glows.
- **Unique Mobs:** spiders and creepers with shapes and tricks of their own, and a giant spider.
- **Byways:** 22 more encounters, with the newer plugins.
- **Armsmaster** and **Skills:** the roll, and sneaking twice to ready a tool, work with a controller and on a touch screen.
- **Diving helmets** are seen from inside.
- **Compendium, Guide** and most other plugins take less of the server's time.

**Fixed**

- **Essentials:** an emoji in a broadcast or a kick reason no longer costs Java players their connection.
- **Landmarks:** the lanterns of the Elder Tree stay up.

**To update from beta 3:** first update Flint to the build named below, since many of these plugins do not run on older ones. Then type `plugins update all` in the server console, get the new plugins you want with `plugins get` (see "Install only some"), and restart. Until that restart the console may say that some new plugins did not start. Or go by "Install everything".

## What you need

- **Flint's [development build](https://github.com/SiderealEmu/FLINT-MC/releases/tag/dev-build), commit `@FLINT@` or newer** (plugin API 0.152). This set was tested on that build.
- Java Edition 26.4.1 or Bedrock Edition 1.26.71.

## Install everything

1. Start Flint once so it makes its folders, then stop it.
2. Download **`flint-plugins-@TAG@.zip`** below and unzip it into Flint's `plugins` folder. If you had older copies of these plugins there, delete those `.wasm` files first, but leave the plugins' own folders: they hold settings and what players have.
3. Start Flint again. Players get a Menu item that lists every plugin and has short animated tutorials; `/menu` opens it too.

A new world is best. In a world you already have, new biomes and places only show up in land nobody has been to yet, with a hard edge where the old land ends.

## Install only some

Every plugin is also a file of its own below. Or type this in the server console and restart:

```
plugins get https://github.com/@REPO@/releases/download/current/plugins.json <plugin>
```

Later, `plugins updates` in the console tells you what has a newer version, and `plugins update all` gets them.

Some go together: `emotes` needs `guide`. `tidewright`'s engines, and the places in `landmarks` that move, need `create`. Airships in `landmarks` need `skywright`. `groundswell` carries `tidewright`'s ships, and `broadside` needs them. `byways` has more to meet with the others beside it. `saga` leads through the other plugins and is best with all of them.

@PLUGINS@

## For Java players, if they like

`flint-companion-@COMPANION@.jar` is an optional mod for 26.4.1, for [Fabric](https://fabricmc.net/use/) and [NeoForge](https://neoforged.net/) alike. Plugin blocks then dig and sound like real ones, and fighting moves have their animations. You also see your own body when you look down (`embody`). With [Iris](https://modrinth.com/mod/iris) and [Sodium](https://modrinth.com/mod/sodium) it also shows `daybreak`'s light, shadows, water and lava. Bedrock needs no mod; `daybreak` works there with Vibrant Visuals.

`horizons` shows land far beyond the view distance to Java players who have [Distant Horizons](https://modrinth.com/mod/distanthorizons) 3.4. That mod had no official file for 26.4.1 when this was written.

## How it was tested, and what is not known yet

- All plugins together were loaded on the Flint build above, and joined with the official Java game and with a scripted Bedrock player.
- The Bedrock side was mostly checked against the game's own files, not looked at on real devices. Not seen on a real phone or console yet: Wilderkin's animals, Handiwork's benches, the villages, Threshold's portals, and much of the newest work.
- **The corner map of `maps`** shows on an Xbox. On an iPhone it did not with older Flint builds, and the fix has not been confirmed there. If it does not show for you, `/minimap item` gives a map to hold.
- **`cumulus`:** an early version flickered and turned black on an Xbox. This one should not, but nobody has seen it on a device yet. If it troubles you, take its file out of the `plugins` folder and restart, and the game's own clouds are back.
- **`farsight`:** the strengths of the spyglass on Bedrock are worked out, not measured, so they may be a little off.
- **Many plugins at once cost a server time.** The Guide's page of each says how heavy it is, from 1 to 10.
- **`/unban` in `essentials`** can't lift bans made without that plugin, such as those from before you installed it. For those, stop the server and take the entry out of `banned-players.json` or `banned-ips.json` in Flint's folder.
- A few parts of Create can't work on Flint yet, such as dyed belts and curved track.
- The web map of `maps` is off until you give it an address (see [its page](https://github.com/@REPO@/tree/@TAG@/plugins/maps)). It has no login, so anyone who can reach the address can see it.

Found a bug? Please [open an issue](https://github.com/@REPO@/issues) and say which edition and device you play on, and which Flint commit the server runs.

`THIRD_PARTY_NOTICES.md` has the credits and licenses of what the plugins are built with. `create` is a port of the [Create](https://github.com/Creators-of-Create/Create) mod and is not affiliated with its team, nor are any of these plugins affiliated with Mojang or Microsoft.
