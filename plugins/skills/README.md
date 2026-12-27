# Skills for Flint

Players get better at what they do. Mining makes a better miner, fighting with a sword a
better swordfighter: 19 skills level up as you play, unlock perks that work by themselves,
and eight abilities you set off yourself. Java and Bedrock players share everything.

It plays like the well-known [mcMMO](https://github.com/mcMMO-Dev/mcMMO) plugin, and is
written from scratch: mcMMO is GPL-licensed, and none of its code, settings or texts are
used here. It is not affiliated with the mcMMO team.

## Skills

| Fighting | Gathering | The rest |
|---|---|---|
| Archery, Axes, Crossbows, Maces, Spears, Swords, Taming, Tridents, Unarmed | Excavation, Fishing, Herbalism, Mining, Woodcutting | Acrobatics, Alchemy, Repair, Salvage, Smelting |

`/skills` opens a screen of its own, on Java and on Bedrock, with every skill's level and
how far the next one is. Click a skill to see its perks, what they do for you right now and
when the next rank comes. The tabs at the side lead to the abilities, the best players, your
party and a page on how it all works; the buttons below switch the experience bars, the
abilities, the sidebar and the messages. `/mining` and so on show a skill in chat.

The screens are drawn with the server's resource pack. Java players without it get a plain
menu of items. Anyone can choose that menu with `/skills plain`, and the owner for everyone
with `drawn_screens = false`. How the screens are made: [`panels`](../../shared/panels).

**Abilities.** Right-click with the tool in hand to ready it, then use it within four
seconds. (Bedrock players can also sneak twice quickly; on a controller or a touch
screen, where sneaking is a switch, that is on and off again. Beside Armsmaster they stand still for it:
with a direction held it is a roll.)

| Ability | Tool | What it does |
|---|---|---|
| Super Breaker | pickaxe | mines faster, with triple drops |
| Giga Drill Breaker | shovel | digs 3x3, with triple experience and treasure |
| Tree Feller | axe | the whole tree comes down |
| Green Terra | hoe | triple drops, crops replant themselves |
| Serrated Strikes | sword | cuts everything around the target, and they bleed |
| Skull Splitter | axe | hits everything around the target |
| Berserk | empty hand | half as much damage again, soft ground gives way |
| Blast Mining | pickaxe | sneak and right-click TNT from afar to set it off |

**Repair and Salvage.** Right-click a block of iron with worn gear to repair it, and a block
of gold to take gear apart. You are asked before enchantments or the item are at risk.

**Alchemy.** Brewing stands you open work faster, and brew eight tonics from awkward potions
(carrot, pumpkin, quartz, kelp, apple, lapis, obsidian, prismarine crystals).

**Call of the Wild.** Sneak and right-click with ten bones, raw cod or apples to call a
wolf, a cat or a horse.

Blocks that players put down teach nothing when broken again, also after a piston moved
them, after they fell, and after a restart.

### Advancements

A tab of advancements goes with it: first levels, mastery of each skill, all abilities, a party.

## Commands

The names in brackets are those mcMMO players know.

| Command | What it does |
|---|---|
| `/skills` (`/mcstats`, `/mcmmo`) | the screens; `stats`, `help`, `plain` (the plain menu, or back), `reload`, or a skill's name |
| `/<skill> [player]` | one skill (`/repairing` for Repair, as `/repair` belongs to Essentials) |
| `/skilltop [skill] [page]` (`/mctop`), `/skillrank` (`/mcrank`), `/inspect` | leaderboards and other players |
| `/skillcooldowns` (`/mccooldown`) | when abilities are ready |
| `/skillability` (`/mcability`), `/xpbar`, `/skillboard`, `/skillnotify` | turn abilities, experience bars, the sidebar and messages on or off |
| `/party help`, `/p <message>`, `/ptp <player>` | parties: shared experience, chat, teleports, no friendly fire |
| `/addlevels`, `/addxp`, `/setlevel` (`/mmoedit`), `/skillreset` | change players' levels, online or not (operators) |
| `/xprate <n>`, `/skillrefresh`, `/skillgod`, `/skillremove` | events and the rest (operators) |

## Settings

The server writes the plugin's settings file on first start, with a comment on each: the
level scale (100 or 1000), the experience curve and rates, every skill and ability on or
off, cooldowns, level loss on death, level caps, diminishing returns, parties and what is
shown. `/skills reload` applies changes.

## Permissions

`skills.skill.<skill>` and `skills.ability.<ability>` are everyone's; refuse them with `/perm`
to take one away. Refuse `skills.limits.cooldown` or `skills.limits.death` to free a player
or group from cooldowns or from losing levels. Commands use `skills.command.*`,
`skills.party*` and `skills.admin.*`.

In a new world on the same server players keep their levels.

## For other plugins

The message `skills:add_xp` with `<uuid> <skill> <amount>` gives experience, and
`skills:level_up` is sent with `<uuid> <skill> <level>`.

## What is missing, for now

Flint's plugin API does not say these things yet, so:

- Mobs from **spawners** (`spawner_mobs`) are known until their chunk is put away. Once they
  come back with it, they count as any other mob.
- Blocks that come down together (Tree Feller, Giga Drill Breaker, Blast Mining) are not
  shown to other plugins one by one, so a plugin that protects land only sees the first.
- Furnaces and brewing stands count for the player who last opened them, and only while
  that player is online. After a restart they have to be opened once more.

## Code

`data.rs` has the skills, perks and their numbers, `xp.rs` what everything is worth and
`treasure.rs` what can be found: no server calls, tested with `cargo test`. `gather.rs`,
`combat.rs`, `crafting.rs`, `brewing.rs` and `fishing.rs` are the skills; `plugin.rs`
levels, abilities and events; `store.rs` and `placed.rs` the database; `party.rs`, `ui.rs`
and `commands.rs` the rest. The tonics are drawn by `tools/gen_skills_textures.py`.
- Nothing here has run the real Bedrock game: a scripted player clicks through the screens,
  and `tools/panel_preview.py` checks and draws them with the game's own screen files. If they
  look wrong on a device, `/skills plain` gives the menu of items.
