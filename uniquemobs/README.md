# Unique Mobs

Zombies, skeletons and their kin get faces and clothes of their own. Many spiders and creepers
are creatures with shapes and tricks of their own. Now and then one of them all is a mini-boss: named,
bigger, better armed and worth the fight. The rarest is the Dread Weaver, a spider as large as a house. Java and Bedrock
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

## Creatures

In place of some of the monsters the game puts into the world. Each has its own shape, movements,
sounds, drops and spawn egg.

| Creature | Where | What it does |
|---|---|---|
| Moss Crawler | green land | Spits poison |
| Rime Crawler | cold land | Spits cold that slows |
| Glow Spinner | caves | Waits on the ceiling and comes down on you; its webs hold you |
| Dune Stalker | deserts and other dry land | Digs itself in and comes up where you stood: watch the dust |
| Briarfuse | green land | Stands as a bush; its thorns poison |
| Rimefuse | cold land | Bursts into cold that freezes you to the spot |
| Emberfuse | dry land, caves | Leaves ground that glows and burns |
| Stormfuse | on the surface | Throws you up, and lightning follows |
| Splitfuse | anywhere | Leaves three fuselings with fuses of their own |
| Grave Crawler | anywhere | Half a dead man, under the ground until you walk over it |
| Rattler | anywhere | Falls into a heap of bones and gets up again, unless you break the heap |

- All the spiders climb walls with their belly to the stone, go up to a ceiling on a thread, run
  along it upside down and let themselves fall. Whoever hits one up there has it down.
- The creepers' kin break no blocks unless `break_blocks` allows it.
- One in four ordinary zombies and skeletons knows a trick: calling the others, a leap, a hop
  backwards, three arrows at once.
- By default 60% of the spiders, 40% of the creepers and 8% of the zombies and skeletons are
  creatures. `[creatures]` in `config.toml` changes that and leaves out single ones.

## The Dread Weaver

One natural spider in 250 is a giant, with a boss's health, name, bar, traits and loot, never near the
spawn point or on the world's first day.

- It spits webs that hold you, drags in who keeps away, and leaps: get out of the ring on the ground.
- Under a roof it goes up on its thread, runs along the ceiling and drops on you. Three arrows cut the
  thread: it crashes and lies there for a while.
- Its young come at 60 and at 25 percent of its health.
- It may leave the Weaver's Fang.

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
| Dread Weaver | spiders | See above |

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
| `/uniquemobs creature <kind> [hide]` | Call a creature, or have it lie in wait | `uniquemobs.admin` |
| `/uniquemobs creatures` | What the creatures near players are doing | `uniquemobs.admin` |
| `/uniquemobs folk [mob]` | Call a mob in a random outfit | `uniquemobs.admin` |
| `/uniquemobs list`, `clear` | The mini-bosses near players; remove them | `uniquemobs.admin` |
| `/uniquemobs reload` | Read `config.toml` again | `uniquemobs.admin` |

`/um` is short for `/uniquemobs`. All chances, limits, strength and loot are in
`plugins/uniquemobs/config.toml`, written on the first start.

## The pictures

The faces and clothes are drawn by `tools/gen_mob_looks.py`, and the creatures with their shapes and
movements by `tools/uniquemobs/beasts.py`; run them again to change them.

## Testing

`tools/uniquemobs_bot.py` (looks and mini-bosses) and `tools/uniquemobs_beasts_bot.py` (what the creatures
do, in parts that can run side by side on servers of their own) play it as a Java player,
`tools/uniquemobs_bedrock.js` as a Bedrock player. Test Bench has two tests for the eye.
