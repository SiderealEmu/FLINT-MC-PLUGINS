# Unique Mobs

Zombies, skeletons and their kin get faces and clothes of their own, and now and then one of
them is a mini-boss: named, bigger, better armed and worth the fight. Java and Bedrock
players both get it through the resource pack the server sends; there is nothing to install.
(A Java player who declines the pack does not see the faces and clothes.)

It needs a Flint server with plugin API 0.67.

## Looks

- 20 drawn faces (a clown, a cook, a grandpa, a pirate...) in the skin colours of zombies,
  husks and drowned, and 8 skulls for skeletons.
- 18 shirts, 10 pairs of trousers and 7 pairs of shoes, mixed at random or as a whole outfit.
  Zombie villagers and zombified piglins wear clothes only.
- They are only looks: no protection, and mobs still burn in daylight. Mobs drop them now and
  then for players to wear.
- Armour a mob came with stays on.

### Custom heads

Player heads work as extra faces, on both editions:

- Put a skin picture (`name.png`, 64x64) into `plugins/uniquemobs/faces/`, or into
  `faces/skeletons/` for skeletons. Names are lowercase letters, digits and `_`.
- Or list heads in `config.toml` by their texture value or link, as head websites give them.
  The plugin fetches each picture once, if `flint.toml` allows it:

  ```toml
  [plugins.network]
  uniquemobs = ["textures.minecraft.net"]
  ```

New heads are worn after the server is restarted, because they go into the resource pack.

## Mini-bosses

| Mini-boss | Comes from | What to look out for |
|---|---|---|
| Butcher | zombies | Wounds that keep bleeding; faster when badly hurt |
| Plague Doctor | zombies | Clouds of poison under your feet |
| Gravedigger | zombies | Digs up more zombies |
| Riot Guard | zombies | Arrows bounce off |
| Sand Pharaoh | husks | Blinds everyone near and calls husks |
| Drowned Admiral | drowned | Drags you to it |
| Dread Ranger | skeletons, bogged, parched | Five arrows at once |
| Frost Reaver | strays | Bursts of cold that slow and hurt |
| Ember Knight | wither skeletons | Fireballs, and a sword that burns |
| Broodmother | spiders | Poison, and cave spiders when it dies |
| Walking Bomb | creepers | A big blast on a long fuse (it breaks no blocks unless you allow it) |

Each comes as a Veteran (★), Elite (★★) or Nightmare (★★★), with one, two or three traits:
Swift, Tough, Brute, Regenerating, Thorny, Vampiric, Blinking, Venomous, Frosty, Stormcaller,
Undying. A boss bar shows its name, health and traits once
you can see it; behind a wall nothing gives it away, and its name shows when you look at it.

One that a player beats leaves experience, valuables, and maybe a piece of its own armour or
its named weapon. The armour protects like iron and can be worn.

By default 1.5% of the monsters that could be one are, more of them far from spawn, none in
the world's first day or near the spawn point, and never from monster spawners.

### Advancements

A tab of advancements goes with them: one for each kind of mini-boss, and for ten, fifty and all of
them. Those beaten before count when a player joins.

## Commands

| Command | What it does | Who |
|---|---|---|
| `/bestiary` | A book of the mini-bosses and how many you beat | everyone |
| `/uniquemobs boss <kind> [1-3]` | Call a mini-boss | `uniquemobs.admin` (operators) |
| `/uniquemobs folk [mob]` | Call a mob in a random outfit | `uniquemobs.admin` |
| `/uniquemobs list`, `clear` | The mini-bosses near players; remove them | `uniquemobs.admin` |
| `/uniquemobs reload` | Read `config.toml` again | `uniquemobs.admin` |

`/um` is short for `/uniquemobs`. All chances, limits, strength and loot are in
`plugins/uniquemobs/config.toml`, written on the first start.

## The pictures

All of them are drawn by `tools/gen_mob_looks.py`; run it again to change them.
