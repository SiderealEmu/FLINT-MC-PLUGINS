**This is a beta.** Expect bugs and missing features, and keep a backup of any world you use it on.

Official plugins for the [Flint](https://github.com/SiderealEmu/FLINT-MC) Minecraft server, for Java and Bedrock players in the same world. Players don't need to install anything.

## New since beta 1

- **Saga** is rewritten: all quests have new words, and what the story tells of (smoke over the first village, notes, sounds, people from the past) is now there to see and hear in the world.
- **Townsfolk** is new: villages of 18 kinds, from hamlets to cities, also in jungles, on mushroom islands, on the sea and below the ground, with their own people, guards and goods. New land only. Update `landmarks`, `fathoms`, `armsmaster`, `emberdeep`, `lastlight` and `guide` with it.
- **Maps** no longer makes the game stop for a moment while it saves its files. It now needs plugin API 0.85 or newer.
- **Horizons** soon shows what players build from far away too. It can also show the Nether and the End, once your Flint has commit `833e56fe`; the build named below does not have it yet.
- **Companion mod** 0.11.1: glass and small lights far away are no brighter than close by.

To update, see "Install everything" below. If you got plugins with `plugins get`, or from beta 1's zip, type `plugins update all` in the server console instead and restart.

## What you need

- **Flint's [development build](https://github.com/SiderealEmu/FLINT-MC/releases/tag/dev-build), commit `@FLINT@` or newer** (plugin API 0.94). This set was tested on that build.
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

Some go together: `emotes` needs `guide`. `tidewright`'s engines, and the places in `landmarks` that move, need `create`. Airships in `landmarks` need `skywright`. `saga` leads through the other plugins and is best with all of them.

@PLUGINS@

## For Java players, if they like

`flint-companion-@COMPANION@.jar` is an optional [Fabric](https://fabricmc.net/use/) mod for 26.4.1. Plugin blocks then dig and sound like real ones, and fighting moves have their animations. With [Iris](https://modrinth.com/mod/iris) and [Sodium](https://modrinth.com/mod/sodium) it also shows `daybreak`'s light, shadows and water. Bedrock needs no mod; `daybreak` works there with Vibrant Visuals.

`horizons` shows land far beyond the view distance to Java players who have [Distant Horizons](https://modrinth.com/mod/distanthorizons) 3.4. That mod had no official file for 26.4.1 when this was written.

## How it was tested, and what is not known yet

- All plugins together were loaded on the Flint build above, and joined with the official Java game and with a scripted Bedrock player.
- The Bedrock side was mostly checked against the game's own files, not looked at on real devices. The newest building repairs, screens, advancements, animated tutorials and Saga's new scenes have not been seen on a real phone or console.
- **The corner map of `maps` did not show on an iPhone** with older Flint builds. The build above has a fix, which has not been confirmed on a device. If it does not show for you, `/minimap item` gives a map to hold.
- **With Vibrant Visuals, `daybreak` once made the picture on an Xbox brighter and brighter.** That should be fixed, but has not been confirmed on an Xbox. If it happens to you, switch Vibrant Visuals off.
- A few parts of Create can't work on Flint yet, such as dyed belts and curved track.
- The web map of `maps` is off until you give it an address (see [its page](https://github.com/@REPO@/tree/@TAG@/maps)). It has no login, so anyone who can reach the address can see it.

Found a bug? Please [open an issue](https://github.com/@REPO@/issues) and say which edition and device you play on, and which Flint commit the server runs.

`THIRD_PARTY_NOTICES.md` has the credits and licenses of what the plugins are built with. `create` is a port of the [Create](https://github.com/Creators-of-Create/Create) mod and is not affiliated with its team, nor are any of these plugins affiliated with Mojang or Microsoft.
