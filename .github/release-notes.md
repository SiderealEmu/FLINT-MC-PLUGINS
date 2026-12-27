**This is a beta.** Expect bugs and missing features, and keep a backup of any world you use it on.

Official plugins for the [Flint](https://github.com/SiderealEmu/FLINT-MC) Minecraft server, for Java and Bedrock players in the same world. Players don't need to install anything.

## New since beta 2

**Fixed**

- **Essentials: `/unban`, `/pardon`, `/unbanip` and `/enchant @s ...` stopped the whole server.** Only operators could type them. If you run beta 2, leave these commands alone until you have updated. `/unban` now lifts bans made with Essentials; it can't yet lift a ban made without it (see below).
- **Saga: the first camp could be missing.** The smoke and the star on the map led to a place with no camp and nobody there. That happened when a server got a new world but kept its plugins' folders, or was killed before the world was saved. Now Saga looks at every start whether the camp stands, and builds a new one if it does not, which can take two minutes. What players have done stays.
- **A new world on the same server** no longer starts with the waystones, homes, warps, map markers and ships of the old one. They come back if you go back to the old world.
- **Skywright:** people on foot no longer slide off a flying ship.
- **Create:** machines and clocks go on after everybody was away. Super glue works on Bedrock and shows a green outline. Chassis show their slime. A wrench joins mechanical crafters at their edges.
- **Tidewright:** the view no longer shakes at the wheel, and lily pads no longer throw the pilot off.
- **Whatsit:** on Bedrock the name follows your aim from block to block.
- **Daybreak:** water is clear at the surface and murkier with the depth. Night vision and a full set of diving gear clear it.
- **Fathoms** and **Landmarks:** the Sea Market, the raft and the diving bell no longer repeat all over the ocean, in new land.

**New plugins**

- **Townsfolk:** villages of 18 kinds, from hamlets to cities, also in jungles, on mushroom islands, on the sea and below the ground, with their own people, guards and goods. They take the place of the game's villages and outposts, in new land only; its settings bring those back.
- **Groundswell:** the open sea moves in high waves of the game's own water, and boats, ships and swimmers ride them. `/waves off` hides them for you. They take up to about 115 kB a second for each player out at sea, before packing.
- **Byways:** chance encounters on the road, with people, animals and odd things that call out to you. `/byways` is the journal and has a switch for whoever wants peace.
- **Heft:** dropped items have weight: they tumble and lie on the ground.
- **Embody:** see your own body, legs and armor when you look down. Bedrock needs nothing for it, Java the companion mod. `/body off` turns it off for you.

**Faster**

- **Horizons** makes far-away land several times as fast.
- Most of the other plugins take less of the server's time, above all **Create**, **Maps**, **Tidewright**, **Heft** and **Saga**.

**To update from beta 2:** first update Flint to the build named below, since some of these plugins do not run on older ones. Then type `plugins update all` in the server console, get the five new plugins with `plugins get` (see "Install only some"), and restart. Or go by "Install everything". Update all plugins together, because the older ones attack Townsfolk's people.

## What you need

- **Flint's [development build](https://github.com/SiderealEmu/FLINT-MC/releases/tag/dev-build), commit `@FLINT@` or newer** (plugin API 0.135). This set was tested on that build.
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

Some go together: `emotes` needs `guide`. `tidewright`'s engines, and the places in `landmarks` that move, need `create`. Airships in `landmarks` need `skywright`. `groundswell` carries `tidewright`'s ships. `byways` has more to meet with the others beside it. `saga` leads through the other plugins and is best with all of them.

@PLUGINS@

## For Java players, if they like

`flint-companion-@COMPANION@.jar` is an optional [Fabric](https://fabricmc.net/use/) mod for 26.4.1. Plugin blocks then dig and sound like real ones, and fighting moves have their animations. You also see your own body when you look down (`embody`). With [Iris](https://modrinth.com/mod/iris) and [Sodium](https://modrinth.com/mod/sodium) it also shows `daybreak`'s light, shadows and water. Bedrock needs no mod; `daybreak` works there with Vibrant Visuals.

`horizons` shows land far beyond the view distance to Java players who have [Distant Horizons](https://modrinth.com/mod/distanthorizons) 3.4. That mod had no official file for 26.4.1 when this was written.

## How it was tested, and what is not known yet

- All plugins together were loaded on the Flint build above, and joined with the official Java game and with a scripted Bedrock player.
- The Bedrock side was mostly checked against the game's own files, not looked at on real devices. The newest building repairs, screens, advancements, animated tutorials, waves, encounters, villages and Saga's new scenes have not been seen on a real phone or console.
- **The corner map of `maps`** shows on an Xbox. On an iPhone it did not with older Flint builds, and the fix has not been confirmed there. If it does not show for you, `/minimap item` gives a map to hold.
- **`/unban` in `essentials`** can't lift bans made without that plugin, such as those from before you installed it. For those, stop the server and take the entry out of `banned-players.json` or `banned-ips.json` in Flint's folder.
- A few parts of Create can't work on Flint yet, such as dyed belts and curved track.
- The web map of `maps` is off until you give it an address (see [its page](https://github.com/@REPO@/tree/@TAG@/plugins/maps)). It has no login, so anyone who can reach the address can see it.

Found a bug? Please [open an issue](https://github.com/@REPO@/issues) and say which edition and device you play on, and which Flint commit the server runs.

`THIRD_PARTY_NOTICES.md` has the credits and licenses of what the plugins are built with. `create` is a port of the [Create](https://github.com/Creators-of-Create/Create) mod and is not affiliated with its team, nor are any of these plugins affiliated with Mojang or Microsoft.
