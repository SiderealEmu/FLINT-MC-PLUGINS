**This is a beta.** Expect bugs and missing features, and keep a backup of any world you use it on.

Official plugins for the [Flint](https://github.com/SiderealEmu/FLINT-MC) Minecraft server, for Java and Bedrock players in the same world. Players don't need to install anything.

## New since beta 2

**Fixed**

- **Saga: the first camp could be missing.** The smoke and the star on the map led to a place with no camp and nobody there. That happened when a server got a new world but kept its plugins' folders, or was killed before the world was saved. Now Saga looks at every start whether the camp stands, and builds a new one if it does not, which can take two minutes. What players have done stays.
- **Skywright:** people on foot no longer slide off a flying ship.
- **Create:** machines and clocks go on after everybody was away. Super glue works on Bedrock and shows a green outline. Chassis show their slime.
- **Tidewright:** the view no longer shakes at the wheel, and lily pads no longer throw the pilot off.

**New plugins**

- **Townsfolk:** villages of 18 kinds, from hamlets to cities, also in jungles, on mushroom islands, on the sea and below the ground, with their own people, guards and goods. They take the place of the game's villages and outposts, in new land only; its settings bring those back.
- **Groundswell:** the open sea moves in waves, and boats, ships and swimmers ride them. `/waves off` hides them for you.
- **Heft:** dropped items have weight. On Java they tumble and lie on the ground; Bedrock shows the game's own floating items.

**Faster**

- **Horizons** makes far-away land several times as fast.
- **Create, Fathoms, Whatsit, Unique Mobs** and **Pangaea** take less of the server's time.

**To update from beta 2:** first update Flint to the build named below, since the new Horizons does not run on older ones. Then type `plugins update all` in the server console, get the three new plugins with `plugins get` (see "Install only some"), and restart. Or go by "Install everything". Update all plugins together, because the older ones attack Townsfolk's people.

## What you need

- **Flint's [development build](https://github.com/SiderealEmu/FLINT-MC/releases/tag/dev-build), commit `@FLINT@` or newer** (plugin API 0.106). This set was tested on that build.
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

Some go together: `emotes` needs `guide`. `tidewright`'s engines, and the places in `landmarks` that move, need `create`. Airships in `landmarks` need `skywright`. `groundswell` carries `tidewright`'s ships. `saga` leads through the other plugins and is best with all of them.

@PLUGINS@

## For Java players, if they like

`flint-companion-@COMPANION@.jar` is an optional [Fabric](https://fabricmc.net/use/) mod for 26.4.1. Plugin blocks then dig and sound like real ones, and fighting moves have their animations. With [Iris](https://modrinth.com/mod/iris) and [Sodium](https://modrinth.com/mod/sodium) it also shows `daybreak`'s light, shadows and water. Bedrock needs no mod; `daybreak` works there with Vibrant Visuals.

`horizons` shows land far beyond the view distance to Java players who have [Distant Horizons](https://modrinth.com/mod/distanthorizons) 3.4. That mod had no official file for 26.4.1 when this was written.

## How it was tested, and what is not known yet

- All plugins together were loaded on the Flint build above, and joined with the official Java game and with a scripted Bedrock player.
- The Bedrock side was mostly checked against the game's own files, not looked at on real devices. The newest building repairs, screens, advancements, animated tutorials, waves, villages and Saga's new scenes have not been seen on a real phone or console.
- **The corner map of `maps` did not show on an iPhone** with older Flint builds. The build above has a fix, which has not been confirmed on a device. If it does not show for you, `/minimap item` gives a map to hold.
- **With Vibrant Visuals, `daybreak` once made the picture on an Xbox brighter and brighter.** That should be fixed, but has not been confirmed on an Xbox. If it happens to you, switch Vibrant Visuals off.
- **A new world on a server you have used before:** the plugins' folders keep what they knew of the old world. Saga notices that; `waystones` still lists the old world's stones. Other plugins may keep old places too.
- `embody` (see your own body when you look down) is not in this beta. It showed players with wrong skins on Bedrock; a fix is on its way into Flint's public build.
- A few parts of Create can't work on Flint yet, such as dyed belts and curved track.
- The web map of `maps` is off until you give it an address (see [its page](https://github.com/@REPO@/tree/@TAG@/maps)). It has no login, so anyone who can reach the address can see it.

Found a bug? Please [open an issue](https://github.com/@REPO@/issues) and say which edition and device you play on, and which Flint commit the server runs.

`THIRD_PARTY_NOTICES.md` has the credits and licenses of what the plugins are built with. `create` is a port of the [Create](https://github.com/Creators-of-Create/Create) mod and is not affiliated with its team, nor are any of these plugins affiliated with Mojang or Microsoft.
