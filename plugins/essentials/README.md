# Essentials for Flint

Server management for a [Flint](https://github.com/SiderealEmu/FLINT-MC) server: homes,
warps, teleport requests, kits, an economy, private messages and mail, moderation, item and
world tools, flying and hiding for staff, and signs that do things. About 155 commands in one plugin, for Java and
Bedrock players alike.

It follows the command names people know from EssentialsX, but it is a new plugin written
for Flint: it shares no code with EssentialsX and is not affiliated with it. It does not
read EssentialsX's data files.

- [COMMANDS.md](COMMANDS.md): every command, its aliases, and every permission.
- [data/config.toml](data/config.toml): every setting, explained.

## Starting

1. Put `essentials.wasm` in the server's `plugins/` folder and restart.
2. Change `plugins/essentials/config.toml` to taste, then `/essentials reload`.
3. Stand where players should arrive and type `/setspawn`.

Homes, balances, bans and everything else that changes while the server runs are kept in
the plugin's own database.

## Who may do what

Every command has a permission, `essentials.<command>`. Ordinary players have the everyday
ones; staff commands need operator level 2 to 4. Change that with Flint's `/perm`:

```
/perm group default add -essentials.tpr      nobody but operators uses /tpr
/perm player Steve add essentials.heal       Steve may heal
/perm group vip add essentials.homes.vip     ten homes for the group vip
```

Someone without a command's permission does not see it at all.

- **Homes:** `[homes] limits` in the config gives each name a number; the highest one a
  player has the permission `essentials.homes.<name>` for counts.
- **Kits:** each is a permission too, `essentials.kits.<name>`. Write them in the config,
  or carry the items and type `/createkit`.
- **Ranks** (the prefix in chat): `essentials.rank.<name>`, the first in the config that
  fits.

## Moderation

`/kick`, `/ban`, `/tempban`, `/banip`, `/mute`, `/jail` and their opposites, with
`/history <player>` for what someone did before. Times are written like `10m`, `2h`, `1d`.
Nobody but the console punishes someone with `essentials.punish.exempt` (owners).

Bans made here are kept by the plugin, not in `banned-players.json`: without the plugin
they do not hold. `/unban` lifts both kinds.

`[protect]` in the config keeps creepers, TNT, fire, fluids and endermen from changing the
world, turns off kinds of damage, and lists blocks and items nobody may use.

## Hiding and looking

`/vanish` takes you out of the world, the player list, `/list`, `/near`, `/seen` and tab
completion for everyone without `essentials.vanish.see`. Nobody reads that you left or came,
you pick nothing up, and you are still hidden when you come back later. Your chat still
carries your name.

`/invsee` and `/enderchest` open the real thing: what you move there moves, if you have
`essentials.invsee.modify` or `essentials.enderchest.modify`, and the server log keeps who
opened what. `/disposal` throws away for good whatever is put in.

`/ptime` and `/pweather` last until the player leaves; `/fly` and its speed stay. A walking
speed is the game's own attribute and stays until `/speed walk 1`.

## Signs

Write a sign whose first line is one of these; clicking it does the rest. Making them needs
`essentials.signs.create` (operators), except `[Trade]`, which everyone may make. Where
line 4 is a price, it is money (`$10`) or goods (`5 diamond`), and may be left empty.

| Line 1 | Line 2 | Line 3 | Line 4 |
|---|---|---|---|
| `[Warp]` | the warp | | price |
| `[Kit]` | the kit | | price |
| `[Spawn]`, `[Heal]`, `[RandomTeleport]` | | | price |
| `[Repair]` | `hand` or `all` | | price |
| `[Enchant]` | `sharpness:2` | | price |
| `[Gamemode]`, `[Time]`, `[Weather]` | `creative`, `day`, `rain`... | | price |
| `[Buy]`, `[Sell]` | how many | the item | the money |
| `[Trade]` | what you want: `$5` or `1 diamond` | what you give, and how many times: `16 bread:5` | |
| `[Free]` | `16 bread` | | |
| `[Workbench]`, `[Anvil]`, `[Grindstone]`, `[Cartography]`, `[Loom]`, `[Smithing]`, `[Stonecutter]` | | | price |
| `[Balance]`, `[Mail]`, `[Info]`, `[Disposal]` | (`[Info]`: its text) | | |

A `[Trade]` sign takes its goods from you when you make it. Click it to collect what it
earned; break it to get everything back. If it is destroyed some other way, you get its
goods back, or when you next join.

## Discord

Make a webhook in a Discord channel's settings and put its address in `[discord] webhook`.
Flint lets a plugin reach only the hosts you name, so add this to `flint.toml`:

```toml
[plugins.network]
essentials = ["discord.com"]
```

Chat, joins and deaths then show up in the channel. Nothing comes back from Discord.

A new world on the same server begins without the homes, warps, jails, spawns and signs of the old one, and `/back` leads nowhere at first. Those places come back if the old world does. Money, kits, mail, bans and all else about players stays.

## For other plugins

Publish a message on the topic `essentials:economy` to use the money:

```json
{"id": 1, "do": "take", "player": "<uuid>", "amount": 250}
```

`do` is `balance`, `give` or `take`, and `amount` is in cents. The answer comes on
`essentials:economy-result`: `{"id": 1, "to": "<your plugin>", "ok": true, "player":
"<uuid>", "balance": 750, "shown": "$7.50"}`. `ok` is false when the player is unknown or
cannot pay.

## What is missing, for now

- Names over heads, and names in Bedrock's player list, stay the players' own.
- `/invsee` and `/enderchest` need their owner online.
- Someone hidden with `/vanish` is still found by mobs and by the game's own commands and
  selectors, and what they do to blocks can be seen.

Flint's own `/tp`, `/give`, `/gamemode`, `/time`, `/weather`, `/clear`, `/xp` and `/kill`
stay as they are. `/ban`, `/kick`, `/msg`, `/me`, `/list` and `/enchant` are this plugin's;
on older Flint servers `/execute run enchant ...` and the like still reach the game's, newer ones have only
this plugin's. There `/unban` cannot lift bans that were made without this plugin.

## Code

`src/commands/` has the commands by subject, listed in `mod.rs`. `plugin.rs` has the events
and the clock, `store.rs` the database, `teleport.rs` waits, requests and random places,
`signs.rs`, `protect.rs` and `chat.rs` what their names say. `items.rs`, `snbt.rs` and
`text.rs` need no server and are tested with `cargo test -p essentials`.

`tools/essentials_bot.py` plays the plugin on a running server with three scripted players.
`tools/essentials_commands.py` writes COMMANDS.md.
