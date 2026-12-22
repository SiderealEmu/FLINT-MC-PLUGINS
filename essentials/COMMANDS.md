# Commands and permissions

Made by `tools/essentials_commands.py` from the plugin's code. A command's permission is
`essentials.<command>`; "for" is who has it unless `/perm` says otherwise (the number is
the operator level).

## Homes, warps, spawn and jails' places

| Command | What it does | For |
|---|---|---|
| `/home [name \| player:name]` (also `/homes`) | Go to one of your homes, or list them | everyone |
| `/sethome [name \| player:name]` (also `/createhome`) | Make a home where you stand | everyone |
| `/delhome <name \| player:name>` (also `/remhome`, `/rmhome`) | Delete a home | everyone |
| `/renamehome <name> <new name>` | Rename a home | everyone |
| `/warp [name] [player]` (also `/warps`) | Go to a warp, or list them | everyone |
| `/setwarp <name>` (also `/createwarp`) | Make a warp where you stand | operators (2) |
| `/delwarp <name>` (also `/remwarp`, `/rmwarp`) | Delete a warp | operators (2) |
| `/warpinfo <name>` | Where a warp is and who made it | operators (2) |
| `/spawn [player]` | Go to the spawn | everyone |
| `/setspawn [newcomers]` | Set the spawn where you stand | admins (3) |

## Teleporting

| Command | What it does | For |
|---|---|---|
| `/tpa <player>` (also `/call`, `/tpask`) | Ask to teleport to a player | everyone |
| `/tpahere <player>` | Ask a player to teleport to you | everyone |
| `/tpaall` | Ask everyone to teleport to you | admins (3) |
| `/tpaccept [player \| *]` (also `/tpyes`) | Accept a teleport request | everyone |
| `/tpdeny [player \| *]` (also `/tpno`) | Refuse a teleport request | everyone |
| `/tpacancel [player]` | Take back your teleport requests | everyone |
| `/tpauto [on \| off]` | Accept every teleport request by itself | everyone |
| `/tptoggle [on \| off] [player]` | Take teleport requests or not | everyone |
| `/tphere <player>` (also `/s`) | Bring a player to you | operators (2) |
| `/tpo <player> [to player]` | Go to a player, whatever they prefer | operators (2) |
| `/tpall [player]` | Bring everyone to you | admins (3) |
| `/tpoffline <player>` (also `/otp`) | Go to where a player was last seen | operators (2) |
| `/tppos <x> <y> <z> [yaw] [pitch] [dimension]` | Go to coordinates | operators (2) |
| `/tpr [player]` (also `/rtp`, `/wild`) | Go somewhere random and safe | everyone |
| `/settpr <center \| min \| max \| reset> [blocks]` | Set where /tpr leads in this dimension | admins (3) |
| `/back [player]` (also `/return`) | Go back to where you were, or died | everyone |
| `/world [overworld \| nether \| end]` | Go to another dimension | operators (2) |
| `/top` | Go to the highest block above you | operators (2) |
| `/bottom` | Go to the lowest free place below you | operators (2) |
| `/jump` (also `/j`, `/jumpto`) | Go to the block you look at | operators (2) |

## Kits

| Command | What it does | For |
|---|---|---|
| `/kit [name] [player]` (also `/kits`) | Take a kit, or see which there are | everyone |
| `/showkit <name>` (also `/kitpreview`) | Look at what is in a kit | everyone |
| `/createkit <name> [cooldown \| once]` (also `/kitcreate`) | Make a kit of what you carry | admins (3) |
| `/delkit <name>` (also `/deletekit`) | Delete a kit made with /createkit | admins (3) |
| `/kitreset <name> [player]` (also `/resetkit`) | Let a player take a kit again at once | admins (3) |

## Money

| Command | What it does | For |
|---|---|---|
| `/balance [player]` (also `/bal`, `/money`) | How much money someone has | everyone |
| `/balancetop [page]` (also `/baltop`) | The richest players | everyone |
| `/pay <player> <amount>` | Give a player some of your money | everyone |
| `/paytoggle [on \| off]` | Take payments or not | everyone |
| `/payconfirmtoggle [on \| off]` | Be asked before paying | everyone |
| `/eco <give \| take \| set \| reset> <player \| *> [amount]` (also `/economy`) | Change a player's money | admins (3) |
| `/sell <hand \| all \| item> [amount]` | Sell items to the server | everyone |
| `/worth [item] [amount]` (also `/price`) | What an item sells for | everyone |
| `/setworth [item] <price>` | Set what an item sells for | admins (3) |

## Talking

| Command | What it does | For |
|---|---|---|
| `/msg <player> <message>` (also `/tell`, `/w`, `/m`, `/pm`, `/whisper`) | Write to a player privately | everyone |
| `/r <message>` (also `/reply`) | Answer the last private message | everyone |
| `/rtoggle [on \| off]` (also `/replytoggle`) | Whether /r answers who wrote last or who you wrote to | everyone |
| `/msgtoggle [on \| off] [player]` | Take private messages or not | everyone |
| `/me <what>` (also `/action`) | Say what you do | everyone |
| `/ignore [player]` (also `/unignore`) | Stop hearing a player, or hear them again | everyone |
| `/mail <read \| clear \| send \| sendtemp \| sendall> ...` | Read and send mail | everyone |
| `/helpop <message>` (also `/amsg`, `/ac`) | Ask the staff for help | everyone |
| `/broadcast <message>` (also `/bc`, `/bcast`, `/shout`) | Say something to everyone | operators (2) |
| `/broadcastworld [dimension] <message>` (also `/bcw`) | Say something to everyone in a dimension | operators (2) |
| `/socialspy [on \| off]` | Read others' private messages | admins (3) |
| `/nick <nickname \| off> \| <player> <nickname \| off>` (also `/nickname`) | Change your nickname | operators (2) |
| `/realname <nickname>` | Who is behind a nickname | everyone |
| `/afk [message]` (also `/away`) | Say that you are away | everyone |

## Moderation

| Command | What it does | For |
|---|---|---|
| `/kick <player> [reason]` | Disconnect a player | admins (3) |
| `/kickall [reason]` | Disconnect everyone else | owners (4) |
| `/ban <player> [reason]` | Ban a player | admins (3) |
| `/tempban <player> <time> [reason]` | Ban a player for a time | admins (3) |
| `/banip <address \| player> [reason]` (also `/ban-ip`) | Ban an address | admins (3) |
| `/tempbanip <address \| player> <time> [reason]` | Ban an address for a time | admins (3) |
| `/unban <player>` (also `/pardon`) | Lift a ban | admins (3) |
| `/unbanip <address \| player>` (also `/pardon-ip`, `/pardonip`) | Lift the ban of an address | admins (3) |
| `/bans [page]` (also `/banlist`) | Who is banned | admins (3) |
| `/mute <player> [time] [reason]` (also `/unmute`, `/silence`) | Stop a player from talking, or let them | admins (3) |
| `/jail <player> [jail] [time] [reason]` (also `/unjail`, `/togglejail`) | Put a player in jail, or let them out | admins (3) |
| `/jails` | The jails there are | admins (3) |
| `/jailedplayers` (also `/jailed`) | Who is in jail | admins (3) |
| `/setjail <name>` (also `/createjail`) | Make a jail where you stand | admins (3) |
| `/deljail <name>` (also `/remjail`, `/rmjail`) | Delete a jail | admins (3) |
| `/history <player>` (also `/punishments`) | What a player was punished for | admins (3) |
| `/sudo <player \| *> <command \| c:message>` | Make a player run a command | owners (4) |

## Players

| Command | What it does | For |
|---|---|---|
| `/heal [player]` | Heal and feed | operators (2) |
| `/feed [player]` (also `/eat`) | Fill the hunger bar | operators (2) |
| `/god [player] [on \| off]` (also `/godmode`, `/tgm`) | Take no damage | admins (3) |
| `/fly [player] [on \| off]` (also `/flight`) | Fly outside creative mode | operators (2) |
| `/speed [fly \| walk] <0-10> [player]` | Fly or walk faster (1 is normal) | operators (2) |
| `/vanish [player] [on \| off]` (also `/v`) | Hide from other players, or come back | operators (2) |
| `/gm <survival \| creative \| adventure \| spectator> [player]` | Change game mode | operators (2) |
| `/gms [player]` | Survival mode | operators (2) |
| `/gmc [player]` | Creative mode | operators (2) |
| `/gma [player]` | Adventure mode | operators (2) |
| `/gmsp [player]` | Spectator mode | operators (2) |
| `/exp [show \| give \| set \| reset] [player] [points \| 5L]` | See or change experience | operators (2) |
| `/potion <effect \| clear> [seconds] [level] [player]` (also `/effects`) | Give effects | operators (2) |
| `/burn <player> <seconds>` | Set a player on fire | admins (3) |
| `/ext [player]` (also `/extinguish`) | Put out a fire | operators (2) |
| `/ice [player]` (also `/freeze`) | Freeze a player for ten seconds | admins (3) |
| `/ping [player]` (also `/latency`) | How long the server takes to reach someone | everyone |
| `/suicide` | Die | everyone |
| `/whois <player>` | What there is to know about a player | operators (2) |
| `/seen <player \| address>` (also `/alts`) | When a player was last here | everyone |
| `/playtime [player]` | How long someone has played | everyone |
| `/list` (also `/online`, `/who`) | Who is online | everyone |
| `/near [blocks]` (also `/nearby`) | Players around you | operators (2) |
| `/getpos [player]` (also `/coords`, `/whereami`) | Where someone is | everyone |
| `/compass` (also `/direction`) | Which way you face | everyone |
| `/depth` (also `/height`) | How far you are from sea level | everyone |

## Items

| Command | What it does | For |
|---|---|---|
| `/i <item> [amount] [enchantment:level name:... lore:...]` | Give yourself an item | operators (2) |
| `/more [amount]` | Fill the stack in your hand | operators (2) |
| `/itemdb [item]` | What the item in your hand is | everyone |
| `/itemname [name]` (also `/rename`) | Name the item in your hand | operators (2) |
| `/itemlore <add \| set \| clear> [line] [text]` (also `/lore`) | Lines under the name of the item in your hand | operators (2) |
| `/enchant <enchantment> [level]` | Enchant the item in your hand | operators (2) |
| `/repair [hand \| all]` (also `/fix`) | Repair what you hold, or everything | operators (2) |
| `/hat [remove]` | Wear what you hold on your head | everyone |
| `/skull [player]` (also `/playerhead`) | Get a player's head | operators (2) |
| `/book [title \| author] [text]` | Open a signed book for writing, or change its title or author | operators (2) |
| `/firework <power <1-3> \| fire [n] \| clear \| shape:... color:... fade:... trail twinkle>` | Change or launch the fireworks in your hand | operators (2) |
| `/condense [item]` (also `/compact`, `/blocks`) | Pack ingots, gems and the like into blocks | everyone |
| `/clearinventory [player] [item \| **] [amount]` (also `/ci`) | Empty an inventory | operators (2) |
| `/clearinventoryconfirmtoggle [on \| off]` | Be asked before /clearinventory | operators (2) |
| `/invsee <player>` (also `/inventorysee`) | Open a player's inventory | operators (2) |
| `/enderchest [player]` (also `/echest`, `/endersee`, `/ec`) | Open an ender chest | operators (2) |
| `/workbench` (also `/craft`, `/wb`, `/crafting`) | Open a crafting table | operators (2) |
| `/anvil` | Open an anvil | operators (2) |
| `/grindstone` | Open a grindstone | operators (2) |
| `/cartographytable` (also `/cartography`, `/carttable`) | Open a cartography table | operators (2) |
| `/loom` | Open a loom | operators (2) |
| `/smithingtable` (also `/smithing`, `/smithtable`) | Open a smithing table | operators (2) |
| `/stonecutter` | Open a stonecutter | operators (2) |
| `/disposal` (also `/trash`, `/bin`) | Throw things away for good | everyone |
| `/powertool [command \| a:command \| c:message \| l: \| d:]` (also `/pt`) | Run a command by using the item in your hand | admins (3) |
| `/powertooltoggle [on \| off]` (also `/ptt`) | Switch your powertools off or on | admins (3) |
| `/unlimited <item \| list \| clear>` (also `/ul`) | Never run out of a block you place | admins (3) |

## The world

| Command | What it does | For |
|---|---|---|
| `/day` | Make it day | operators (2) |
| `/night` | Make it night | operators (2) |
| `/noon` | Make it noon | operators (2) |
| `/sun [time]` (also `/clearsky`) | Clear the sky | operators (2) |
| `/rain [time]` | Let it rain | operators (2) |
| `/storm [time]` (also `/thunder`) | Start a thunderstorm | operators (2) |
| `/ptime <time \| @time \| reset> [player]` (also `/playertime`) | A time of day only you see (with @ it stands still) | operators (2) |
| `/pweather <sun \| rain \| storm \| reset> [player]` (also `/playerweather`) | A weather only you see | operators (2) |
| `/lightning [player]` (also `/smite`, `/shock`) | Strike with lightning | admins (3) |
| `/tree [kind]` | Grow a tree where you look | admins (3) |
| `/bigtree [spruce \| jungle \| dark_oak]` | Grow a big tree where you look | admins (3) |
| `/break` | Remove the block you look at | admins (3) |
| `/spawnmob <mob[,rider...]> [amount] [baby] [name:...]` (also `/mob`) | Spawn mobs where you look | admins (3) |
| `/spawner <mob> [delay]` (also `/changems`) | Change the spawner you look at | admins (3) |
| `/remove <monsters \| animals \| mobs \| drops \| arrows \| boats \| minecarts \| xp \| paintings \| all \| mob> [blocks]` (also `/butcher`, `/killall`) | Remove mobs and things around | admins (3) |
| `/editsign <set <1-4> <text> \| clear [1-4] \| copy \| paste>` (also `/sign`) | Change the sign you look at | operators (2) |

## Fun

| Command | What it does | For |
|---|---|---|
| `/fireball [small \| large \| arrow \| skull \| egg \| snowball \| dragon \| wind]` | Throw a fireball | admins (3) |
| `/kittycannon` | Throw an exploding cat | admins (3) |
| `/beezooka` | Throw an exploding bee | admins (3) |
| `/antioch` (also `/grenade`) | Drop lit TNT where you look | admins (3) |
| `/nuke [player]` | Rain TNT on players | owners (4) |

## The server

| Command | What it does | For |
|---|---|---|
| `/motd` | The message of the day | everyone |
| `/rules` | The rules of this server | everyone |
| `/info` (also `/about`) | About this server | everyone |
| `/gc` (also `/lag`, `/tps`, `/uptime`) | How the server is doing | operators (2) |
| `/pong [text]` (also `/echo`) | Pong! | everyone |
| `/essentials [help [page] \| reload \| version]` (also `/ess`) | This plugin's commands, or reload its config | everyone |

## Other permissions

| Permission | What it allows | For |
|---|---|---|
| `essentials.back.death` | Return to where you died with /back | everyone |
| `essentials.back.others` | Send others back | operators (2) |
| `essentials.home.others` | Visit others' homes | operators (2) |
| `essentials.sethome.others` | Set and delete others' homes | operators (2) |
| `essentials.homes.unlimited` | Any number of homes | owners (4) |
| `essentials.warp.others` | Send others to warps | operators (2) |
| `essentials.spawn.others` | Send others to the spawn | operators (2) |
| `essentials.tptoggle.exempt` | Teleport requests reach players who turned them off | operators (2) |
| `essentials.tptoggle.others` | Turn others' teleport requests on or off | operators (2) |
| `essentials.tpr.others` | Send others somewhere random | operators (2) |
| `essentials.teleport.dimensions` | Teleport between dimensions where the config forbids it | operators (2) |
| `essentials.bypass.teleport-delay` | Teleport without the wait | operators (2) |
| `essentials.bypass.teleport-cooldown` | Teleport again at once | operators (2) |
| `essentials.bypass.teleport-move` | Move while waiting to teleport | operators (2) |
| `essentials.bypass.cooldown` | Commands without a cooldown | operators (2) |
| `essentials.bypass.cost` | Commands without a cost | operators (2) |
| `essentials.kits.exempt` | Kits without a cooldown or cost | operators (2) |
| `essentials.kit.others` | Give kits to others | operators (2) |
| `essentials.balance.others` | See others' balances | everyone |
| `essentials.sell.hand` | Sell what you hold | everyone |
| `essentials.sell.bulk` | Sell everything you carry | everyone |
| `essentials.afk.others` | Mark others as away | operators (2) |
| `essentials.afk.kickexempt` | Not kicked for being away | operators (2) |
| `essentials.chat.color` | Colours in chat | operators (2) |
| `essentials.chat.format` | Bold, italic and the like in chat | operators (2) |
| `essentials.chat.magic` | Scrambled text in chat | owners (4) |
| `essentials.chat.shout` | Reach everyone with ! when chat is local | everyone |
| `essentials.chat.ignoreexempt` | Heard by players who ignore you | admins (3) |
| `essentials.msg.color` | Colours in private messages | operators (2) |
| `essentials.msg.format` | Bold, italic and the like in private messages | operators (2) |
| `essentials.msg.magic` | Scrambled text in private messages | owners (4) |
| `essentials.msgtoggle.exempt` | Private messages reach players who turned them off | operators (2) |
| `essentials.msgtoggle.others` | Turn others' private messages on or off | operators (2) |
| `essentials.nick.color` | Colours in nicknames | operators (2) |
| `essentials.nick.format` | Bold, italic and the like in nicknames | operators (2) |
| `essentials.nick.magic` | Scrambled text in nicknames | owners (4) |
| `essentials.nick.others` | Change others' nicknames | operators (2) |
| `essentials.signs.color` | Colours on signs | operators (2) |
| `essentials.signs.format` | Bold, italic and the like on signs | operators (2) |
| `essentials.signs.magic` | Scrambled text on signs | owners (4) |
| `essentials.signs.use` | Use signs such as [Warp] | everyone |
| `essentials.signs.create` | Make signs such as [Warp] | operators (2) |
| `essentials.signs.trade` | Make [Trade] signs that swap your own goods | everyone |
| `essentials.mail.send` | Send mail | everyone |
| `essentials.mail.sendall` | Send mail to everyone | admins (3) |
| `essentials.socialspy.commands` | See the commands others type while spying | admins (3) |
| `essentials.notify` | Told about kicks, bans, mutes and jails | operators (2) |
| `essentials.helpop.receive` | Reads calls for help | operators (2) |
| `essentials.punish.exempt` | Cannot be kicked, banned, muted or jailed by a player | owners (4) |
| `essentials.seen.ip` | See addresses and other accounts from them | admins (3) |
| `essentials.heal.others` | Heal others | operators (2) |
| `essentials.feed.others` | Feed others | operators (2) |
| `essentials.god.others` | Make others invulnerable | admins (3) |
| `essentials.gamemode.others` | Change others' game mode | operators (2) |
| `essentials.potion.others` | Give others effects | operators (2) |
| `essentials.exp.others` | See and change others' experience | operators (2) |
| `essentials.clearinventory.others` | Clear others' inventories | admins (3) |
| `essentials.fly.others` | Let others fly | operators (2) |
| `essentials.speed.others` | Change others' speed | operators (2) |
| `essentials.vanish.others` | Hide others | admins (3) |
| `essentials.vanish.see` | See players who are hidden | operators (2) |
| `essentials.ext.others` | Put out others | operators (2) |
| `essentials.ice.others` | Freeze others | operators (2) |
| `essentials.ptime.others` | Change the time others see | operators (2) |
| `essentials.pweather.others` | Change the weather others see | operators (2) |
| `essentials.invsee.modify` | Change inventories you look into | admins (3) |
| `essentials.enderchest.others` | Look into others' ender chests | admins (3) |
| `essentials.enderchest.modify` | Change others' ender chests | admins (3) |
| `essentials.enchant.unsafe` | Enchantments beyond the game's levels | admins (3) |
| `essentials.repair.all` | Repair everything you carry at once | operators (2) |
| `essentials.editsign.others` | Change signs with /editsign | operators (2) |
| `essentials.reload` | Read the config again with /essentials reload | owners (4) |
| `essentials.build` | Build, where the config asks for this permission | everyone |
| `essentials.protect.bypass` | Use what the config's lists forbid | admins (3) |
| `essentials.homes.<name>` | The number of homes set for `<name>` in the config | owners (4) |
| `essentials.kits.<name>` | The kit `<name>` | the kit's `level` in the config |
| `essentials.rank.<name>` | The rank and prefix `<name>` | the rank's `level` in the config |
